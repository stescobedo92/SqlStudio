using System.Data;
using System.Data.Common;
using System.Diagnostics;
using System.Globalization;
using System.Text;
using System.Text.Json;
using Microsoft.Data.SqlClient;
using Microsoft.Data.Sqlite;

if (args is ["--check-auth"])
{
    Session.CheckAuthentication();
    return;
}

// Un proceso por sesión. El protocolo es JSON por tuberías privadas, sin puertos ni argumentos secretos.
Console.InputEncoding = Console.OutputEncoding = new UTF8Encoding(false);
var output = Console.Out;
Console.SetOut(TextWriter.Null);
var json = new JsonSerializerOptions(JsonSerializerDefaults.Web);
using var session = new Session();
CancellationTokenSource? cancel = null;
Task pending = Task.CompletedTask;
while (Console.ReadLine() is { } line)
{
    var request = JsonSerializer.Deserialize<Request>(line, json) ?? throw new InvalidDataException();
    if (request.Op == "cancel")
    {
        cancel?.Cancel();
        continue;
    }
    await pending;
    cancel?.Dispose();
    cancel = new CancellationTokenSource();
    var token = cancel.Token;
    pending = Task.Run(async () =>
    {
        var response = await session.Handle(request, token);
        await output.WriteLineAsync(JsonSerializer.Serialize(response, json));
        await output.FlushAsync();
    });
}
cancel?.Cancel();
await pending;
cancel?.Dispose();

record Request(string Op, string? Auth, string? Server, string? Database, string? User,
               string? Password, bool Trust, Batch[]? Batches, string? Language = null, int OwnerPid = 0);
record Batch(string Text, int Count, int Line);
record DbObject(string Schema, string Name, string Kind);
record Grid(string[] Columns, List<string?[]> Rows, List<string> Kinds, bool Truncated);
sealed class Reply
{
    public string? Error { get; set; }
    public string Database { get; set; } = "";
    public List<string> Databases { get; } = [];
    public List<DbObject> Objects { get; } = [];
    public List<Grid> Sets { get; } = [];
    public List<string> Messages { get; } = [];
    public long Affected { get; set; }
    public long Elapsed { get; set; }
    public bool Connected { get; set; }
}

sealed class Session : IDisposable
{
    DbConnection? db;
    Reply current = new();
    int budget;
    bool cellTruncated;
    bool spanish;
    bool azureDatabase;
    string T(string en, string es) => spanish ? es : en;
    const int CellLimit = 8192;
    // La sesión procesa un solo lector a la vez. Reutilizar los búferes entre filas.
    readonly char[] textBuffer = new char[CellLimit + 1];
    readonly byte[] binaryBuffer = new byte[CellLimit / 2 + 1];

    // Prueba sin red del proveedor publicado, incluidos los componentes opcionales de Entra.
    public static void CheckAuthentication()
    {
        var example = new Request("connect", "windows", "localhost", "prueba", "usuario",
            "dummy;Encrypt=False", false, null);
        foreach (var method in new[] { "windows", "sql", "entra", "azure" })
        {
            using var connection = SqlServer(example with { Auth = method, Trust = method is "entra" or "azure",
                Server = method == "azure" ? "tcp:example.database.windows.net,1433" : example.Server });
            var options = new SqlConnectionStringBuilder(connection.ConnectionString);
            bool valid = method switch
            {
                "windows" => options.IntegratedSecurity && options.Password.Length == 0,
                "sql" => options.Authentication == SqlAuthenticationMethod.SqlPassword
                    && options.Password == example.Password && options.UserID == example.User,
                _ => options.Authentication == SqlAuthenticationMethod.ActiveDirectoryInteractive
                    && options.Password.Length == 0 && options.UserID == example.User
                    && SqlAuthenticationProvider.GetProvider(options.Authentication) is ActiveDirectoryAuthenticationProvider
                    && (method != "azure" || (options.DataSource == "tcp:example.database.windows.net,1433"
                        && options.InitialCatalog == example.Database))
            };
            if (!valid || options.TrustServerCertificate || options.PersistSecurityInfo ||
                !options.Encrypt.Equals(SqlConnectionEncryptOption.Mandatory))
                throw new InvalidOperationException($"Configuración de autenticación no válida para {method}.");
        }
    }

    // This worker runs without a console. WAM must be owned by the actual
    // SQL Studio window, even when the login dialog is hosted out of process.
    void ConfigureInteractiveSignIn(int ownerPid)
    {
        if (!OperatingSystem.IsWindows()) return;
        using var owner = Process.GetProcessById(ownerPid);
        var hwnd = owner.MainWindowHandle;
        if (hwnd == IntPtr.Zero)
            throw new InvalidOperationException(T("No SQL Studio window is available for Microsoft sign-in. Try again from the app.",
                "No se encontró la ventana de SQL Studio para el inicio de sesión. Vuelve a intentarlo desde la aplicación."));
        var method = SqlAuthenticationMethod.ActiveDirectoryInteractive;
        if (SqlAuthenticationProvider.GetProvider(method) is not ActiveDirectoryAuthenticationProvider provider)
            throw new InvalidOperationException(T("Missing Microsoft Entra sign-in provider.", "Falta el proveedor de Microsoft Entra."));
        provider.SetParentActivityOrWindowFunc(() => hwnd);
    }

    static SqlConnection SqlServer(Request r)
    {
        if (string.IsNullOrWhiteSpace(r.Server)) throw new ArgumentException("Server is required.");
        bool entra = r.Auth is "entra" or "azure";
        var options = new SqlConnectionStringBuilder
        {
            DataSource = r.Server,
            InitialCatalog = r.Database ?? "",
            ApplicationName = "SQL Studio",
            Pooling = false,
            Encrypt = SqlConnectionEncryptOption.Mandatory,
            TrustServerCertificate = r.Trust && !entra,
            ConnectTimeout = entra ? 120 : 15,
            PersistSecurityInfo = false
        };
        switch (r.Auth)
        {
            case "windows":
                options.IntegratedSecurity = true;
                break;
            case "entra":
            case "azure":
                options.Authentication = SqlAuthenticationMethod.ActiveDirectoryInteractive;
                if (!string.IsNullOrWhiteSpace(r.User)) options.UserID = r.User;
                break;
            case "sql":
                if (string.IsNullOrWhiteSpace(r.User)) throw new ArgumentException("Username is required.");
                options.Authentication = SqlAuthenticationMethod.SqlPassword;
                options.UserID = r.User;
                options.Password = r.Password ?? "";
                break;
            default:
                throw new ArgumentException("Unknown authentication type.");
        }
        return new SqlConnection(options.ConnectionString);
    }

    public async Task<Reply> Handle(Request request, CancellationToken token)
    {
        spanish = request.Language == "es";
        CultureInfo.CurrentUICulture = CultureInfo.GetCultureInfo(spanish ? "es" : "en");
        current = new Reply();
        budget = 4_000_000;
        int firstLine = 1;
        var watch = Stopwatch.StartNew();
        try
        {
            switch (request.Op)
            {
                case "checkwindow" when db is SqliteConnection:
                    ConfigureInteractiveSignIn(request.OwnerPid);
                    break;
                case "connect" when db is null:
                    bool demo = request.Auth == "demo";
                    if (request.Auth is "entra" or "azure") ConfigureInteractiveSignIn(request.OwnerPid);
                    azureDatabase = request.Auth == "azure";
                    db = demo ? new SqliteConnection("Data Source=:memory:;Pooling=False") : SqlServer(request);
                    if (db is SqlConnection sql)
                        sql.InfoMessage += (_, e) => Message(e.Message);
                    await db.OpenAsync(token);
                    if (demo)
                    {
                        using var seed = db.CreateCommand();
                        seed.CommandText = Sample.Data;
                        await seed.ExecuteNonQueryAsync(token);
                    }
                    await Catalog(db, token);
                    break;
                case "catalog" when db != null:
                    if (!azureDatabase && db is SqlConnection && !string.IsNullOrWhiteSpace(request.Database)
                        && db.Database != request.Database)
                        await db.ChangeDatabaseAsync(request.Database, token);
                    await Catalog(db, token);
                    break;
                case "query" when db != null:
                    foreach (var batch in request.Batches ?? [])
                    {
                        firstLine = batch.Line;
                        for (int i = 0; i < batch.Count; i++)
                        {
                            token.ThrowIfCancellationRequested();
                            await Execute(db, batch.Text, token);
                        }
                    }
                    break;
                default:
                    throw new InvalidOperationException(T("No open connection.", "No hay una sesión abierta."));
            }
        }
        catch (Exception) when (token.IsCancellationRequested) { current.Error = T("Operation cancelled.", "Operación cancelada."); }
        catch (OperationCanceledException) { current.Error = T("Operation cancelled.", "Operación cancelada."); }
        catch (SqlException e)
        {
            var line = e.LineNumber > 0 && string.IsNullOrEmpty(e.Procedure) ? firstLine - 1 + e.LineNumber : e.LineNumber;
            var location = line > 0 ? $" · {e.Procedure} {T("line", "línea")} {line}" : "";
            current.Error = $"SQL Server · {e.Number}{location}\n{Describe(e)}";
        }
        catch (Exception e) { current.Error = Describe(e); }
        if (current.Error != null && !string.IsNullOrEmpty(request.Password))
            current.Error = current.Error.Replace(request.Password, "••••", StringComparison.Ordinal);
        current.Elapsed = watch.ElapsedMilliseconds;
        current.Connected = db?.State == ConnectionState.Open;
        if (current.Connected) current.Database = db!.Database;
        return current;
    }

    static string Describe(Exception error)
    {
        // Preserve provider error codes and inner causes, without dumping a
        // stack trace, a connection string, or the request into the UI.
        var messages = new List<string>();
        for (Exception? e = error; e != null && messages.Count < 8; e = e.InnerException)
        {
            string summary = e is Microsoft.Identity.Client.MsalException auth
                ? $"{auth.ErrorCode} · {auth.Message}" : e.Message;
            if (!string.IsNullOrWhiteSpace(summary) && !messages.Contains(summary)) messages.Add(summary);
        }
        return string.Join("\n", messages);
    }

    void Message(string message)
    {
        if (current.Messages.Count < 250) current.Messages.Add(message[..Math.Min(message.Length, 4096)]);
    }

    async Task Catalog(DbConnection conn, CancellationToken token)
    {
        bool demo = conn is SqliteConnection;
        using var cmd = conn.CreateCommand();
        if (demo || azureDatabase) current.Databases.Add(conn.Database);
        else
        {
            cmd.CommandText = "SELECT name FROM sys.databases WHERE state = 0 AND HAS_DBACCESS(name) = 1 ORDER BY name";
            try
            {
                using var databases = await cmd.ExecuteReaderAsync(token);
                while (await databases.ReadAsync(token)) current.Databases.Add(databases.GetString(0));
            }
            catch (SqlException e) when (!token.IsCancellationRequested) { Message(e.Message); }
            if (!current.Databases.Contains(conn.Database)) current.Databases.Add(conn.Database);
        }
        cmd.CommandText = demo
            ? "SELECT 'main', name, type FROM sqlite_schema WHERE type IN ('table','view') AND name NOT LIKE 'sqlite_%' ORDER BY name"
            : """
              SELECT SCHEMA_NAME(schema_id), name,
              CASE type WHEN 'U' THEN 'table' WHEN 'V' THEN 'view' ELSE 'proc' END
              FROM sys.objects WHERE type IN ('U','V','P') AND is_ms_shipped = 0
              ORDER BY 1, 2
              """;
        using var reader = await cmd.ExecuteReaderAsync(token);
        while (await reader.ReadAsync(token))
            current.Objects.Add(new(reader.GetString(0), reader.GetString(1), reader.GetString(2)));
    }

    async Task Execute(DbConnection conn, string batch, CancellationToken token)
    {
        using var interrupt = conn is SqliteConnection { Handle: { } handle }
            ? token.Register(() => SQLitePCL.raw.sqlite3_interrupt(handle))
            : default;
        token.ThrowIfCancellationRequested();
        using var command = conn.CreateCommand();
        command.CommandTimeout = 60;
        command.CommandText = batch;
        using var reader = await command.ExecuteReaderAsync(CommandBehavior.SequentialAccess, token);
        do
        {
            if (reader.FieldCount == 0) continue;
            if (current.Sets.Count >= 32 || budget <= 0)
            {
                Message(T("Result limit reached.", "Se alcanzó el límite de resultados visibles."));
                continue;
            }
            int columns = Math.Min(reader.FieldCount, 256);
            var names = Enumerable.Range(0, columns).Select(i =>
                string.IsNullOrEmpty(reader.GetName(i)) ? $"{T("Column", "Columna")} {i + 1}" : reader.GetName(i)).ToArray();
            var rows = new List<string?[]>();
            var kinds = new List<string>();
            var types = new char[columns];
            cellTruncated = false;
            bool truncated = columns < reader.FieldCount;
            while (await reader.ReadAsync(token))
            {
                if (rows.Count == 1000 || budget <= 0) { truncated = true; break; }
                var row = new string?[columns];
                for (int i = 0; i < columns; ++i)
                {
                    row[i] = await ReadCell(reader, i, types, token);
                    budget -= (row[i]?.Length ?? 0) + 16;
                }
                rows.Add(row);
                kinds.Add(new string(types));
            }
            if (cellTruncated) Message(T("Long values were shortened in result ", "Se acortaron valores largos en el resultado ") + (current.Sets.Count + 1) + ".");
            current.Sets.Add(new(names, rows, kinds, truncated || cellTruncated));
        } while (await reader.NextResultAsync(token));
        current.Affected += Math.Max(0, reader.RecordsAffected);
    }

    async Task<string?> ReadCell(DbDataReader reader, int i, char[] types, CancellationToken token)
    {
        types[i] = 's';
        if (await reader.IsDBNullAsync(i, token)) return null;
        const int limit = CellLimit;
        if (reader is SqlDataReader sql)
        {
            string type = sql.GetDataTypeName(i);
            if (type is "char" or "nchar" or "text" or "ntext" or "varchar" or "nvarchar")
            {
                using var text = sql.GetTextReader(i);
                var buffer = textBuffer;
                int count = await text.ReadBlockAsync(buffer, token);
                return count > limit ? Shorten(buffer) : new string(buffer, 0, count);
            }
            if (type is "binary" or "varbinary" or "image" or "timestamp")
            {
                using var stream = sql.GetStream(i);
                var bytes = binaryBuffer;
                int count = await stream.ReadAtLeastAsync(bytes, bytes.Length, false, token);
                return Binary(bytes.AsSpan(0, count));
            }
            if (type is "decimal" or "numeric")
            {
                types[i] = 'n';
                return sql.GetSqlDecimal(i).ToString();
            }
        }
        var raw = reader.GetValue(i);
        types[i] = raw switch
        {
            bool => 'b',
            byte or short or int or long or decimal or double or float => 'n',
            _ => 's'
        };
        if (raw is byte[] data) return Binary(data);
        string value = raw switch
        {
            DateTime date => date.ToString("yyyy-MM-dd HH:mm:ss.fffffff", CultureInfo.InvariantCulture),
            DateTimeOffset offset => offset.ToString("O", CultureInfo.InvariantCulture),
            var item => Convert.ToString(item, CultureInfo.InvariantCulture) ?? ""
        };
        return value.Length > limit ? Shorten(value) : value;
    }

    string Shorten(ReadOnlySpan<char> value)
    {
        cellTruncated = true;
        int end = char.IsHighSurrogate(value[CellLimit - 1]) ? CellLimit - 1 : CellLimit;
        return string.Concat(value[..end], "…");
    }

    string Binary(ReadOnlySpan<byte> value)
    {
        if (value.Length <= CellLimit / 2) return "0x" + Convert.ToHexString(value);
        cellTruncated = true;
        return "0x" + Convert.ToHexString(value[..(CellLimit / 2)]) + "…";
    }

    public void Dispose() => db?.Dispose();
}
