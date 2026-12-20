using System.Data;
using System.Data.Common;
using System.Diagnostics;
using System.Globalization;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using Microsoft.Data.SqlClient;
using Microsoft.Data.Sqlite;

if (args is ["--check-auth"])
{
    Session.CheckAuthentication();
    await Assistant.CheckProviders();
    await Session.CheckDatabaseTask();
    Subscriptions.CheckProtocol();
    ReadQuery.Check();
    ProductionGuard.Check();
    Formatter.Check();
    Analyzer.Check();
    Edits.Check();
    ExportSink.Check();
    KillTarget.Check();
    await Scripting.CheckColumns();
    ShowplanCheck.Check();
    PlanReader.Check();
    Session.CheckPlanLimits();
    VariableFinder.Check();
    QueryParameters.Check();
    await Assistant.CheckRewrite();
    return;
}

// Un proceso por sesión. El protocolo es JSON por tuberías privadas, sin puertos ni argumentos secretos.
Console.InputEncoding = Console.OutputEncoding = new UTF8Encoding(false);
var output = Console.Out;
Console.SetOut(TextWriter.Null);
var json = new JsonSerializerOptions(JsonSerializerDefaults.Web);
using var session = new Session(reply =>
{
    output.WriteLine(JsonSerializer.Serialize(reply, json));
    output.Flush();
});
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
               string? Password, bool Trust, Batch[]? Batches, string? Language = null, int OwnerPid = 0,
               bool Progress = false, bool LimitSimple = true, string? Schema = null, string? Name = null, string? Action = null,
               string? Provider = null, string? Model = null, string? Key = null, ChatMessage[]? Messages = null,
               string? Context = null, bool Write = false, bool Agent = false, bool Share = false,
               bool ActualPlan = false, bool Statistics = false, EditChange[]? Changes = null, ExportTarget? Export = null,
               string? View = null, string? Sort = null, JsonElement? Session = null, string? Login = null, string? Since = null,
               QueryParameter[]? Parameters = null);
record Batch(string Text, int Count, int Line);
record DbObject(string Schema, string Name, string Kind);
record Grid(string[] Columns, List<string?[]> Rows, List<string> Kinds, bool Truncated);
sealed class Reply
{
    public bool Azure { get; set; }
    public List<ChatActivity> Steps { get; } = [];
    public ChatActivity? Activity { get; init; }
    public string? Answer { get; set; }
    public string? Account { get; set; }
    public string? Script { get; set; }
    public bool Partial { get; init; }
    public bool Cancelled { get; set; }
    public string? Error { get; set; }
    public string Database { get; set; } = "";
    public List<string> Databases { get; } = [];
    public List<DbObject> Objects { get; } = [];
    public List<Grid> Sets { get; } = [];
    public List<string> Messages { get; } = [];
    public long Affected { get; set; }
    public long Elapsed { get; set; }
    public bool Connected { get; set; }
    // Line of a SQL Server error in the executed text, outside any procedure.
    public int? ErrorLine { get; set; }
    // @@TRANCOUNT read on the session after a query. Null when not read.
    public int? Transactions { get; set; }
    public bool ReadOnly { get; set; }
    public List<Formatted> Formatted { get; } = [];
    // Execution plans: the estimated plan, or the actual plans of an editor run.
    public List<Plan> Plans { get; } = [];
    // T-SQL analysis findings. Nothing runs to produce them.
    public List<Problem> Problems { get; } = [];
    // One entry per result set of an editor run: its base table, or null when the grid cannot edit it.
    public List<EditSource?> Editable { get; } = [];
    // The change that rolled back an apply.
    public EditConflict? Conflict { get; set; }
    // The schema model of one database, or one schema of it, for schema compare.
    public SchemaModel.Model? Model { get; set; }
    // Export all rows: progress while the run lasts, then the files written.
    public Exported? Exported { get; set; }
    // The live Activity Monitor's sessions or top queries.
    public MonitorSnapshot? Monitor { get; set; }
    // Variables a script uses but never declares, for the parameters dialog.
    public List<ScriptVariable> Variables { get; } = [];
}

sealed partial class Session(Action<Reply> publish) : IDisposable
{
    DbConnection? db;
    Reply current = new();
    int budget;
    bool cellTruncated;
    bool spanish;
    bool azureDatabase;
    SqlConnection? azureMaster;
    bool progress;
    // One entry per result set of the current editor run, from browse metadata.
    List<EditCandidate?>? candidates;
    // The cell just read was shortened, so the grid must not edit it.
    bool shortened;
    readonly Stopwatch watch = new();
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
        string running = "";
        progress = request.Progress && request.Op is "query" or "agentquery";
        var chat = new ChatStream(request.Progress && request.Op == "chat"
            ? activity => publish(new Reply { Partial = true, Activity = activity }) : null);
        watch.Restart();
        try
        {
            switch (request.Op)
            {
                case "account" when db is null:
                    current.Account = await Subscriptions.Account(request, token);
                    break;
                case "chat" when db is null && request.Provider is "codex" or "claude-code":
                    (current.Account, current.Answer) = await Subscriptions.Chat(request, chat, token);
                    break;
                case "chat" when db is null:
                    current.Answer = await Assistant.Ask(request, chat, token);
                    break;
                // Ask AI in the editor: the same providers and checks as the chat,
                // with the rewrite instructions, on a worker without a database.
                case "rewrite" when db is null && request.Provider is "codex" or "claude-code":
                    (current.Account, current.Answer) = await Subscriptions.Chat(request, chat, token);
                    break;
                case "rewrite" when db is null:
                    current.Answer = await Assistant.Ask(request, chat, token);
                    break;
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
                    if (db is SqlConnection sqlDb)
                    {
                        using var edition = sqlDb.CreateCommand();
                        edition.CommandText = "SELECT CAST(SERVERPROPERTY('EngineEdition') AS int)";
                        azureDatabase = (int)(await edition.ExecuteScalarAsync(token))! == 5;
                        if (azureDatabase && !db.Database.Equals("master", StringComparison.OrdinalIgnoreCase))
                            azureMaster = SqlServer(request with { Database = "master" });
                    }
                    await Catalog(db, token);
                    break;
                case "catalog" when db != null:
                    if (!azureDatabase && db is SqlConnection && !string.IsNullOrWhiteSpace(request.Database)
                        && db.Database != request.Database)
                        await db.ChangeDatabaseAsync(request.Database, token);
                    await Catalog(db, token);
                    break;
                case "script" when db != null:
                    current.Script = await Scripting.Generate(db, request, token);
                    break;
                case "members" when db != null:
                    await Scripting.Members(db, request, current.Objects, token);
                    break;
                case "columns" when db != null:
                    await Scripting.Columns(db, request, current.Objects, token);
                    break;
                case "create" when db is SqlConnection server:
                    await CreateDatabase(server, request, token);
                    break;
                case "task" when db != null:
                    await RunDatabaseTask(request, token);
                    break;
                case "agentquery" when db != null:
                    await RunApprovedQuery(request, token);
                    break;
                case "classify":
                    current.ReadOnly = await OnLargeStack(() => ProductionGuard.ReadOnly(request.Batches ?? []));
                    break;
                case "variables":
                    (var variables, var unreadable) = await OnLargeStack(() => (VariableFinder.Find(request.Batches ?? [], out var problem), problem));
                    current.Variables.AddRange(variables);
                    if (unreadable is { Line: var at, Message: var why })
                    {
                        current.ErrorLine = at;
                        current.Error = $"{T("Syntax error", "Error de sintaxis")} · {T("line", "línea")} {at}\n" +
                            (why ?? T("Invalid SQL.", "SQL no válido."));
                    }
                    break;
                case "format":
                    (var layout, var invalid) = await OnLargeStack(() => (Formatter.Format(request.Batches ?? [], out var error), error));
                    current.Formatted.AddRange(layout);
                    if (invalid is { Line: var row, Message: var problem })
                    {
                        current.ErrorLine = row;
                        current.Error = $"{T("Syntax error", "Error de sintaxis")} · {T("line", "línea")} {row}\n" +
                            (problem ?? T("Invalid SQL.", "SQL no válido."));
                    }
                    break;
                case "analyze":
                    // Parses only, like classify and format, on a worker without a connection.
                    current.Problems.AddRange(await OnLargeStack(() => Analyzer.Analyze(request.Batches ?? [])));
                    break;
                case "transaction" when db is SqlConnection server && request.Action is "commit" or "rollback":
                    // Fixed statements only, and only from an explicit button in the app.
                    using (var end = server.CreateCommand())
                    {
                        end.CommandTimeout = 60;
                        end.CommandText = request.Action == "commit" ? "WHILE @@TRANCOUNT > 0 COMMIT;" : "IF @@TRANCOUNT > 0 ROLLBACK;";
                        await end.ExecuteNonQueryAsync(token);
                    }
                    break;
                case "monitor" when db is SqlConnection server:
                    await Monitor(server, request, token);
                    break;
                case "kill" when db is SqlConnection server:
                    // Only after the app's confirmation, and its Production check on Production.
                    await Kill(server, request, token);
                    break;
                case "monitor" or "kill" when db is SqliteConnection:
                    throw new InvalidOperationException(T("The Activity Monitor needs SQL Server. The SQLite sample has no sessions to watch.",
                        "El monitor de actividad requiere SQL Server. El ejemplo SQLite no tiene sesiones que observar."));
                case "plan" when db is SqlConnection server:
                    await EstimatedPlan(server, request.Batches ?? [], batch => (firstLine, running) = (batch.Line, batch.Text), token);
                    break;
                case "plan" when db is SqliteConnection:
                    throw new InvalidOperationException(T("Execution plans need SQL Server. The SQLite sample has no SHOWPLAN.",
                        "Los planes de ejecución requieren SQL Server. El ejemplo SQLite no tiene SHOWPLAN."));
                case "query" when db != null:
                    // Values are checked before anything runs, then bound to each batch that uses them.
                    var bound = QueryParameters.Prepare(request.Parameters, db is SqliteConnection, T);
                    // An actual plan or I/O statistics wrap the run in fixed SET statements.
                    var capture = Capture(db, request);
                    planBudget = MaxPlansChars;
                    // Browse metadata tells which result sets the grid may edit.
                    candidates = db is SqlConnection ? [] : null;
                    // Export all rows: the folder and format are checked before anything runs.
                    exporting = request.Export is { } target ? ExportSink.Open(target, T) : null;
                    exportReported = 0;
                    try
                    {
                        foreach (var (on, _) in capture) await SetOption(db, on, token);
                        capturePlans = request.ActualPlan && db is SqlConnection;
                        int position = 0;
                        foreach (var batch in request.Batches ?? [])
                        {
                            firstLine = batch.Line;
                            running = batch.Text;
                            for (int i = 0; i < batch.Count; i++)
                            {
                                token.ThrowIfCancellationRequested();
                                // An export reads every row, so it never adds TOP to a simple SELECT *.
                                await Execute(db, batch.Text, request.LimitSimple && request.Batches is [{ Count: 1 }] && exporting == null, token,
                                    browse: batch.Count == 1 && Edits.Browsable(batch.Text), bound: bound, position: position);
                            }
                            position++;
                        }
                        if (exporting != null) FinishExport(exporting);
                    }
                    finally
                    {
                        capturePlans = false;
                        if (exporting != null) AbandonExport(exporting);
                        exporting = null;
                        if (capture.Length > 0 && !await Restore(db!, capture.Reverse().Select(c => c.Off)))
                            EndSession(request.ActualPlan ? "STATISTICS XML" : "STATISTICS IO, TIME");
                    }
                    // Only after the whole run succeeded: fixed metadata SQL, one entry
                    // per result set, and no query for a set without a candidate. A
                    // failure here only turns editing off.
                    if (db is SqlConnection { State: ConnectionState.Open } editor && candidates is { Count: > 0 })
                    {
                        try { await Edits.Confirm(editor, candidates, current.Editable, token); }
                        catch (Exception) { current.Editable.Clear(); }
                    }
                    candidates = null;
                    break;
                case "edit" when db is SqlConnection server:
                    // Parameterized statements in one transaction, only from Apply in the app.
                    Message(await Edits.Apply(server, request, current, T, token));
                    break;
                case "schemamodel" when db is SqlConnection server:
                    // Fixed catalog SQL with the names as parameters. Reads only.
                    current.Model = await SchemaModel.Read(server, request, step =>
                    {
                        if (request.Progress) publish(new Reply { Partial = true, Activity = new ChatActivity("schema", step) });
                    }, T, token);
                    break;
                case "schemamodel" when db is SqliteConnection:
                    throw new InvalidOperationException(T("Schema compare needs SQL Server. The SQLite sample has no catalog views.",
                        "La comparación de esquemas requiere SQL Server. El ejemplo SQLite no tiene vistas de catálogo."));
                case "edit" when db is SqliteConnection:
                    throw new InvalidOperationException(T("Editing rows in the grid needs SQL Server.",
                        "Editar filas en la cuadrícula requiere SQL Server."));
                default:
                    throw new InvalidOperationException(T("No open connection.", "No hay una sesión abierta."));
            }
        }
        catch (Exception) when (token.IsCancellationRequested)
        {
            current.Cancelled = true;
            current.Error = T("Operation cancelled.", "Operación cancelada.");
        }
        catch (OperationCanceledException e) { current.Error = Describe(e); }
        catch (SqlException e)
        {
            var line = e.LineNumber > 0 && string.IsNullOrEmpty(e.Procedure) ? firstLine - 1 + e.LineNumber : e.LineNumber;
            // A line inside a procedure or dynamic SQL counts from that text, not the editor's.
            if (request.Op is "query" or "plan" && e.LineNumber > 0 && string.IsNullOrEmpty(e.Procedure) && !DynamicSql().IsMatch(running))
                current.ErrorLine = line;
            var procedure = string.IsNullOrEmpty(e.Procedure) ? "" : $"{e.Procedure} ";
            var location = line > 0 ? $" · {procedure}{T("line", "línea")} {line}" : "";
            current.Error = $"SQL Server · {e.Number}{location}\n{Describe(e)}";
        }
        catch (Exception e) { current.Error = Describe(e); }
        if (current.Error != null && !string.IsNullOrEmpty(request.Key))
            current.Error = current.Error.Replace(request.Key, "••••", StringComparison.Ordinal);
        if (current.Error != null && !string.IsNullOrEmpty(request.Password))
            current.Error = current.Error.Replace(request.Password, "••••", StringComparison.Ordinal);
        candidates = null;
        if (request.Op is "query" or "agentquery" or "transaction" or "edit")
            current.Transactions = await OpenTransactions();
        current.Azure = azureDatabase;
        current.Elapsed = watch.ElapsedMilliseconds;
        current.Connected = db?.State == ConnectionState.Open;
        if (current.Connected) current.Database = db!.Database;
        return current;
    }

    // ScriptDom parses and generates recursively. Deeply nested SQL needs more
    // stack than a pool thread has, and running out ends the process.
    static Task<T> OnLargeStack<T>(Func<T> work)
    {
        var done = new TaskCompletionSource<T>(TaskCreationOptions.RunContinuationsAsynchronously);
        var thread = new Thread(() =>
        {
            try { done.SetResult(work()); }
            catch (Exception e) { done.SetException(e); }
        }, 256 * 1024 * 1024) { IsBackground = true };
        thread.Start();
        return done.Task;
    }

    // Reads @@TRANCOUNT with fixed SQL in its own command, also after a
    // cancellation, so the app can warn before the session ends.
    async Task<int?> OpenTransactions()
    {
        if (db is SqliteConnection) return 0;
        if (db is not SqlConnection { State: ConnectionState.Open } server) return null;
        try
        {
            using var probe = server.CreateCommand();
            probe.CommandTimeout = 5;
            probe.CommandText = "SELECT @@TRANCOUNT";
            return Convert.ToInt32(await probe.ExecuteScalarAsync(CancellationToken.None), CultureInfo.InvariantCulture);
        }
        // An unknown count leaves the app's last known state in place.
        catch (Exception) { return null; }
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
              CASE type WHEN 'U' THEN 'table' WHEN 'V' THEN 'view' WHEN 'P' THEN 'proc'
                        WHEN 'SN' THEN 'synonym' WHEN 'SO' THEN 'sequence' WHEN 'TR' THEN 'trigger'
                        ELSE 'function' END
              FROM sys.objects WHERE type IN ('U','V','P','SN','SO','FN','IF','TF','TR','FS','FT') AND is_ms_shipped = 0
              ORDER BY 1, 2
              """;
        using var reader = await cmd.ExecuteReaderAsync(token);
        while (await reader.ReadAsync(token))
            current.Objects.Add(new(reader.GetString(0), reader.GetString(1), reader.GetString(2)));
    }

    // Only a complete, plain SELECT * over one identifier is eligible. Do not
    // change statements with predicates, hints, joins, comments or further SQL.
    // One extra row lets the UI distinguish exactly 1000 from a truncated set.
    [GeneratedRegex(@"\A\s*SELECT\s+\*\s+FROM\s+(?:[a-z_][a-z_0-9]*|\[(?:[^\]]|\]\])+\])(?:\s*\.\s*(?:[a-z_][a-z_0-9]*|\[(?:[^\]]|\]\])+\])){0,2}\s*;?\s*\z",
        RegexOptions.IgnoreCase | RegexOptions.CultureInvariant | RegexOptions.NonBacktracking)]
    private static partial Regex PlainSelect();

    // EXEC('…') and sp_executesql report lines of their own text with no procedure name.
    [GeneratedRegex(@"\bexec(?:ute)?\s*\(|sp_executesql",
        RegexOptions.IgnoreCase | RegexOptions.CultureInvariant | RegexOptions.NonBacktracking)]
    private static partial Regex DynamicSql();

    async Task Execute(DbConnection conn, string batch, bool singleStatement, CancellationToken token, bool browse = false,
        IReadOnlyList<QueryParameters.Prepared>? bound = null, int position = 0)
    {
        using var interrupt = conn is SqliteConnection { Handle: { } handle }
            ? token.Register(() => SQLitePCL.raw.sqlite3_interrupt(handle))
            : default;
        token.ThrowIfCancellationRequested();
        using var command = conn.CreateCommand();
        command.CommandTimeout = 60;
        bool limited = singleStatement && conn is SqlConnection && batch.Length <= 1024 && PlainSelect().IsMatch(batch);
        command.CommandText = limited ? batch.Insert(batch.IndexOf('*'), "TOP (1001) ") : batch;
        // Parameters of the run, only those this batch uses. Never SQL text.
        if (bound is { Count: > 0 }) QueryParameters.Bind(command, bound, position);
        // KeyInfo adds base table names and hidden key columns after the
        // visible ones. The grid reads only the visible columns.
        browse = browse && candidates != null && conn is SqlConnection;
        using var reader = await command.ExecuteReaderAsync(
            CommandBehavior.SequentialAccess | (browse ? CommandBehavior.KeyInfo : CommandBehavior.Default), token);
        // This worker owns a background thread. Keep cancellation independent of
        // synchronous, sequential reads without creating a Task for every cell.
        using var cancellation = conn is SqlConnection ? token.Register(command.Cancel) : default;
        do
        {
            if (reader.FieldCount == 0) continue;
            if (capturePlans && IsShowplan(reader))
            {
                ReadPlans(reader, true, token);
                continue;
            }
            if (exporting != null)
            {
                ExportSet(reader, conn, browse, token);
                continue;
            }
            if (current.Sets.Count >= 32 || budget <= 0)
            {
                Message(T("Result limit reached.", "Se alcanzó el límite de resultados visibles."));
                continue;
            }
            int columns = Math.Min(reader.VisibleFieldCount, 256);
            var names = Enumerable.Range(0, columns).Select(i =>
                string.IsNullOrEmpty(reader.GetName(i)) ? $"{T("Column", "Columna")} {i + 1}" : reader.GetName(i)).ToArray();
            var rows = new List<string?[]>();
            var kinds = new List<string>();
            var types = new char[columns];
            cellTruncated = false;
            bool truncated = columns < reader.VisibleFieldCount;
            var candidate = browse ? Edits.Candidate(reader, columns) : null;
            var sqlTypes = reader is SqlDataReader
                ? Enumerable.Range(0, columns).Select(reader.GetDataTypeName).ToArray() : null;
            while (reader.Read())
            {
                token.ThrowIfCancellationRequested();
                if (rows.Count == 1000 || budget <= 0)
                {
                    truncated = true;
                    if (limited) Message(T("Simple SELECT limited by SQL Studio. See Query → Limit simple SELECT *.",
                        "SQL Studio limitó la consulta. Consulta → Limitar SELECT * simple."));
                    break;
                }
                var row = new string?[columns];
                for (int i = 0; i < columns; ++i)
                {
                    row[i] = ReadCell(reader, i, types, sqlTypes?[i]);
                    // A shortened value is not the stored one: `t` keeps the grid from editing it.
                    if (shortened) (types[i], shortened) = ('t', false);
                    budget -= (row[i]?.Length ?? 0) + 16;
                }
                rows.Add(row);
                kinds.Add(new string(types));
                if (progress && current.Sets.Count == 0 && (rows.Count == 16 || watch.ElapsedMilliseconds >= 150))
                {
                    progress = false;
                    // Serialize synchronously before reusing the row buffers.
                    publish(new Reply { Partial = true, Connected = true, Database = conn.Database,
                        Elapsed = watch.ElapsedMilliseconds, Sets = { new(names, rows, kinds, true) } });
                }
            }
            if (cellTruncated) Message(T("Long values were shortened in result ", "Se acortaron valores largos en el resultado ") + (current.Sets.Count + 1) + ".");
            current.Sets.Add(new(names, rows, kinds, truncated || cellTruncated));
            candidates?.Add(candidate);
        } while (await reader.NextResultAsync(token));
        current.Affected += Math.Max(0, reader.RecordsAffected);
    }

    string? ReadCell(DbDataReader reader, int i, char[] types, string? type)
    {
        types[i] = 's';
        if (reader.IsDBNull(i)) return null;
        const int limit = CellLimit;
        if (reader is SqlDataReader sql)
        {
            if (type is "char" or "nchar" or "text" or "ntext" or "varchar" or "nvarchar")
            {
                var buffer = textBuffer;
                int count = (int)sql.GetChars(i, 0, buffer, 0, buffer.Length);
                return count > limit ? Shorten(buffer) : new string(buffer, 0, count);
            }
            if (type is "binary" or "varbinary" or "image" or "timestamp")
            {
                var bytes = binaryBuffer;
                int count = (int)sql.GetBytes(i, 0, bytes, 0, bytes.Length);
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
        cellTruncated = shortened = true;
        int end = char.IsHighSurrogate(value[CellLimit - 1]) ? CellLimit - 1 : CellLimit;
        return string.Concat(value[..end], "…");
    }

    string Binary(ReadOnlySpan<byte> value)
    {
        if (value.Length <= CellLimit / 2) return "0x" + Convert.ToHexString(value);
        cellTruncated = shortened = true;
        return "0x" + Convert.ToHexString(value[..(CellLimit / 2)]) + "…";
    }

    async Task CreateDatabase(SqlConnection server, Request request, CancellationToken token)
    {
        var name = request.Database?.Trim() ?? "";
        if (name.Length is 0 or > 128 || name.Any(char.IsControl))
            throw new ArgumentException(T("Invalid database name.", "Nombre de base de datos no válido."));
        var master = azureMaster ?? server;
        try
        {
            if (master != server) await master.OpenAsync(token);
            using var command = master.CreateCommand();
            command.CommandTimeout = 180;
            command.CommandText = "CREATE DATABASE " + Scripting.Quote(name);
            await command.ExecuteNonQueryAsync(token);
            Message(T("Database created", "Base de datos creada") + " · " + name);
        }
        finally
        {
            if (azureMaster != null) await azureMaster.CloseAsync();
        }
    }

    public void Dispose()
    {
        azureMaster?.Dispose();
        db?.Dispose();
    }
}
