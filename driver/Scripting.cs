using System.Data.Common;
using Microsoft.Data.SqlClient;
using Microsoft.Data.Sqlite;
using Microsoft.SqlServer.Management.Common;
using Microsoft.SqlServer.Management.Smo;

// Only metadata is read here. Generated SQL is returned to the editor for review.
static class Scripting
{
    public static string Quote(string name) => "[" + name.Replace("]", "]]") + "]";
    static string SqliteQuote(string name) => "\"" + name.Replace("\"", "\"\"") + "\"";

    static DbCommand Metadata(DbConnection db, string schema, string name)
    {
        var cmd = db.CreateCommand();
        foreach (var (key, value) in new[] { ("@schema", schema), ("@name", name) })
        {
            var parameter = cmd.CreateParameter();
            parameter.ParameterName = key;
            parameter.Value = value;
            cmd.Parameters.Add(parameter);
        }
        return cmd;
    }

    public static async Task Members(DbConnection db, Request r, List<DbObject> items, CancellationToken token)
    {
        using var cmd = Metadata(db, r.Schema ?? "", r.Name ?? "");
        cmd.CommandText = db is SqliteConnection
            ? """
              SELECT type, name, CASE WHEN pk <> 0 THEN 'PK' ELSE 'column' END
              FROM pragma_table_xinfo(@name) WHERE @schema='main' ORDER BY cid
              """
            : """
              DECLARE @id int=OBJECT_ID(QUOTENAME(@schema) + N'.' + QUOTENAME(@name));
              SELECT TYPE_NAME(c.user_type_id), c.name,
                     CASE WHEN EXISTS(SELECT 1 FROM sys.index_columns k JOIN sys.indexes i
                       ON i.object_id=k.object_id AND i.index_id=k.index_id
                       WHERE k.object_id=@id AND k.column_id=c.column_id AND i.is_primary_key=1)
                       THEN 'PK' ELSE 'column' END
              FROM sys.columns c WHERE c.object_id=@id AND c.is_hidden=0 ORDER BY column_id;
              SELECT type_desc, name, 'index' FROM sys.indexes WHERE object_id=@id AND name IS NOT NULL
              UNION ALL SELECT type_desc, name, 'constraint' FROM sys.objects WHERE parent_object_id=@id
              ORDER BY 1,2;
              """;
        using var reader = await cmd.ExecuteReaderAsync(token);
        do
        {
            while (await reader.ReadAsync(token))
                items.Add(new(reader.IsDBNull(0) ? "" : reader.GetString(0), reader.GetString(1), reader.GetString(2)));
        } while (await reader.NextResultAsync(token));
    }

    // Column names for autocompletion. The SQL is fixed and the names travel as
    // parameters. sys.all_columns also covers system views such as sys.objects,
    // which sys.columns leaves out. An unknown or malformed name yields no rows.
    public static async Task Columns(DbConnection db, Request r, List<DbObject> items, CancellationToken token)
    {
        using var cmd = Metadata(db, r.Schema ?? "", r.Name ?? "");
        cmd.CommandText = db is SqliteConnection
            ? "SELECT name, type FROM pragma_table_info(@name) WHERE @schema = 'main' ORDER BY cid"
            : """
              SELECT name, TYPE_NAME(user_type_id) FROM sys.all_columns
              WHERE object_id = OBJECT_ID(QUOTENAME(@schema) + N'.' + QUOTENAME(@name)) AND is_hidden = 0
              ORDER BY column_id
              """;
        using var reader = await cmd.ExecuteReaderAsync(token);
        while (items.Count < 4096 && await reader.ReadAsync(token))
            items.Add(new(reader.IsDBNull(1) ? "" : reader.GetString(1), reader.GetString(0), "column"));
    }

    // Offline check of the SQLite lookup: names are data, never SQL.
    public static async Task CheckColumns()
    {
        using var db = new SqliteConnection("Data Source=:memory:;Pooling=False");
        await db.OpenAsync();
        using (var create = db.CreateCommand())
        {
            create.CommandText = """
                CREATE TABLE "a""); DROP TABLE b; --" (id INTEGER, "na me" TEXT);
                CREATE TABLE b (x INTEGER);
                """;
            await create.ExecuteNonQueryAsync();
        }
        Request Lookup(string schema, string name) =>
            new("columns", null, null, null, null, null, false, null, Schema: schema, Name: name);
        List<DbObject> found = [], other = [], missing = [];
        await Columns(db, Lookup("main", "a\"); DROP TABLE b; --"), found, default);
        await Columns(db, Lookup("temp", "b"), other, default);
        await Columns(db, Lookup("main", "b'); DROP TABLE b; --"), missing, default);
        List<DbObject> b = [];
        await Columns(db, Lookup("main", "b"), b, default);
        if (found is not [{ Name: "id", Schema: "INTEGER" }, { Name: "na me", Kind: "column" }]
            || other.Count != 0 || missing.Count != 0 || b is not [{ Name: "x" }])
            throw new InvalidDataException("Column lookup check failed.");
    }

    public static async Task<string> Generate(DbConnection db, Request r, CancellationToken token)
    {
        string schema = r.Schema ?? "", name = r.Name ?? "";
        bool sample = db is SqliteConnection;
        string Q(string id) => sample ? SqliteQuote(id) : Quote(id);
        string target = Q(schema) + "." + Q(name);
        using var cmd = Metadata(db, schema, name);
        cmd.CommandText = sample
            ? """
              SELECT s.type, c.name, c.hidden, s.sql
              FROM sqlite_schema s JOIN pragma_table_xinfo(s.name) c
              WHERE s.name = @name AND s.type IN ('table','view') AND @schema='main'
              ORDER BY c.cid
              """
            : """
              SELECT CASE WHEN o.type = 'V' THEN 'view' ELSE 'table' END, c.name,
                     CASE WHEN c.is_computed = 1 OR c.is_identity = 1 OR c.system_type_id = 189
                          OR c.generated_always_type <> 0 THEN 1 ELSE 0 END
              FROM sys.objects o JOIN sys.columns c ON o.object_id = c.object_id
              WHERE o.type IN ('U','V') AND o.name = @name AND o.schema_id = SCHEMA_ID(@schema)
                AND c.is_hidden = 0 ORDER BY c.column_id
              """;
        string? kind = null, definition = null;
        List<string> all = [], writable = [];
        using (var reader = await cmd.ExecuteReaderAsync(token))
        {
            while (await reader.ReadAsync(token))
            {
                kind ??= reader.GetString(0);
                string column = Q(reader.GetString(1));
                all.Add(column);
                if (reader.GetInt32(2) == 0) writable.Add(column);
                if (sample) definition ??= reader.GetString(3);
            }
        }
        if (kind == null) throw new InvalidOperationException("Object not found or metadata unavailable.");
        var drop = "DROP " + kind.ToUpperInvariant() + " " + target + ";";
        switch (r.Action)
        {
            case "select":
                var columns = string.Join(",\n       ", all);
                return sample ? $"SELECT {columns}\nFROM {target}\nLIMIT 1000;"
                              : $"SELECT TOP (1000) {columns}\nFROM {target};";
            case "insert":
                if (writable.Count == 0) return $"INSERT INTO {target} DEFAULT VALUES;";
                return $"INSERT INTO {target}\n    ({string.Join(", ", writable)})\nVALUES\n    (" +
                    string.Join(", ", writable.Select((_, i) => $"@value{i + 1}")) + ");";
            case "update" when writable.Count > 0:
                return $"UPDATE {target}\nSET " + string.Join(",\n    ", writable.Select((c, i) =>
                    $"{c} = @value{i + 1}")) + "\nWHERE 1 = 0;";
            case "delete":
                return $"DELETE FROM {target}\nWHERE 1 = 0;";
            case "drop": return drop;
            case "alter" when kind == "table":
                return $"ALTER TABLE {target}\n    ADD <column_name> <data_type> NULL;";
            case "create" or "recreate" or "alter":
                break;
            default: throw new InvalidOperationException("Unsupported script action.");
        }
        if (sample)
        {
            if (r.Action == "alter") throw new InvalidOperationException("SQLite does not support ALTER VIEW.");
            return (r.Action == "recreate" ? drop + "\n\n" : "") + definition + ";";
        }

        // Use the open session so Entra credentials never have to be exported.
        var connection = new ServerConnection((SqlConnection)db);
        using var registration = token.Register(connection.Cancel);
        var server = new Server(connection);
        var catalog = server.Databases[db.Database];
        var options = new ScriptingOptions {
            SchemaQualify = true, IncludeDatabaseContext = false, ScriptSchema = true,
            Indexes = true, DriAll = true, Triggers = true, ExtendedProperties = true
        };
        if (kind == "view" && r.Action == "alter")
        {
            var view = catalog.Views[name, schema];
            if (view.IsEncrypted) throw new InvalidOperationException("The view definition is encrypted.");
            return view.ScriptHeader(true) + "\n" + view.TextBody;
        }
        var statements = kind == "table"
            ? catalog.Tables[name, schema].Script(options)
            : catalog.Views[name, schema].Script(options);
        token.ThrowIfCancellationRequested();
        if (statements.Count == 0) throw new InvalidOperationException("No visible definition.");
        return (r.Action == "recreate" ? drop + "\nGO\n" : "") +
            string.Join("\nGO\n", statements.Cast<string>());
    }
}
