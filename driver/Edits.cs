using System.Data;
using System.Data.Common;
using System.Data.SqlTypes;
using System.Globalization;
using System.Text;
using Microsoft.Data.SqlClient;

// One column of an editable result set, from the table's own metadata.
// Writable: SET and INSERT may give it a value. Comparable: an optimistic
// check may compare it with the value the grid loaded.
record EditColumn(string Name, string Type, int MaxLength, int Precision, int Scale, bool Nullable,
                  bool Key, bool Writable, bool Comparable);

// The base table of a result set the grid may edit, with one entry per result
// column: null for a column that is an expression or that the table lacks.
record EditSource(string Database, string Schema, string Table, bool Temporary, EditColumn?[] Columns);

// One value of a change, as the grid shows it. Null is SQL NULL.
record EditValue(string Column, string? Value);

// A pending change: "update", "insert" or "delete". Row is the grid row, for messages.
record EditChange(string Kind, int Row, EditValue[]? Key, EditValue[]? Set, EditValue[]? Check);

// The change that did not affect exactly one row, which rolled everything back.
record EditConflict(int Change, int Row, int Affected);

// What browse metadata says about one result set while its rows are read.
sealed record EditCandidate(string? Catalog, string? Schema, string Table, string?[] Columns);

// Safe data editing in the result grid. A result set is editable only when it
// comes from one base table with a primary key or a unique key on NOT NULL
// columns, and every key column is in the result. Metadata comes from fixed
// SQL with parameters. Changes run as parameterized statements in one
// transaction, each of which must affect exactly one row.
static class Edits
{
    public const int MaxChanges = 5000;

    static readonly HashSet<string> Supported = new(StringComparer.OrdinalIgnoreCase)
    {
        "bit", "tinyint", "smallint", "int", "bigint", "decimal", "numeric", "money", "smallmoney",
        "float", "real", "date", "datetime", "datetime2", "smalldatetime", "datetimeoffset", "time",
        "char", "varchar", "nchar", "nvarchar", "binary", "varbinary", "uniqueidentifier", "timestamp"
    };

    public static string Quote(string name) => "[" + name.Replace("]", "]]") + "]";

    // KeyInfo makes SqlClient put SET NO_BROWSETABLE ON in front of the batch,
    // on its first line. A batch that must start with CREATE or ALTER, such as
    // CREATE PROCEDURE or CREATE VIEW, would then fail, so it runs without
    // browse metadata. So does a batch without SELECT, which returns no rows
    // the grid could edit.
    public static bool Browsable(string batch)
    {
        if (!batch.Contains("select", StringComparison.OrdinalIgnoreCase)) return false;
        int i = 0, depth = 0;
        while (i < batch.Length)
        {
            if (depth > 0)
            {
                if (batch.AsSpan(i).StartsWith("*/")) { depth--; i += 2; }
                else if (batch.AsSpan(i).StartsWith("/*")) { depth++; i += 2; }
                else i++;
            }
            else if (char.IsWhiteSpace(batch[i]) || batch[i] == ';') i++;
            else if (batch.AsSpan(i).StartsWith("--"))
            {
                int end = batch.IndexOf('\n', i);
                i = end < 0 ? batch.Length : end + 1;
            }
            else if (batch.AsSpan(i).StartsWith("/*")) { depth = 1; i += 2; }
            else break;
        }
        int start = i;
        while (i < batch.Length && (char.IsLetter(batch[i]) || batch[i] == '_')) i++;
        var first = batch[start..i];
        return !first.Equals("CREATE", StringComparison.OrdinalIgnoreCase)
            && !first.Equals("ALTER", StringComparison.OrdinalIgnoreCase);
    }

    public static string Target(string schema, string table, bool temporary) =>
        temporary ? Quote(table) : Quote(schema) + "." + Quote(table);

    // From the browse metadata of the current result set. Null when the set
    // reads more than one table, as a join does, or no table at all.
    public static EditCandidate? Candidate(DbDataReader reader, int columns)
    {
        if (reader is not SqlDataReader) return null;
        System.Collections.ObjectModel.ReadOnlyCollection<DbColumn> schema;
        try { schema = reader.GetColumnSchema(); }
        catch (Exception) { return null; }
        (string, string, string, string)? source = null;
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (var column in schema)
        {
            if (string.IsNullOrEmpty(column.BaseTableName))
            {
                // Hidden browse columns always name their table.
                if (column.IsHidden == true) return null;
                continue;
            }
            var table = (column.BaseServerName ?? "", column.BaseCatalogName ?? "", column.BaseSchemaName ?? "", column.BaseTableName);
            if (source is { } known && known != table) return null;
            source = table;
            // The same base column twice means the table appears twice, as in a self-join.
            if (column.IsExpression != true && !seen.Add(BaseName(column))) return null;
        }
        if (source is not var (server, catalog, owner, name) || server.Length > 0) return null;
        var names = new string?[columns];
        for (int i = 0; i < columns && i < schema.Count; i++)
        {
            var column = schema[i];
            if (column.IsHidden == true || column.IsExpression == true || string.IsNullOrEmpty(column.BaseTableName)) continue;
            names[i] = BaseName(column);
        }
        return new(catalog, owner, name, names);
    }

    static string BaseName(DbColumn column) =>
        string.IsNullOrEmpty(column.BaseColumnName) ? column.ColumnName : column.BaseColumnName;

    // Fixed metadata SQL. The names travel as parameters. A temporary table
    // lives in tempdb, so its query reads tempdb's catalog views.
    const string Describe = """
        DECLARE @id int = OBJECT_ID(CASE WHEN @schema = N'' THEN QUOTENAME(@table)
                                         ELSE QUOTENAME(@schema) + N'.' + QUOTENAME(@table) END);
        SELECT SCHEMA_NAME(o.schema_id), o.name FROM sys.objects AS o WHERE o.object_id = @id AND o.type = 'U';
        SELECT c.name, TYPE_NAME(c.system_type_id), c.max_length, c.precision, c.scale, c.is_nullable,
               c.is_identity, c.is_computed, c.generated_always_type, c.is_hidden, c.system_type_id, c.user_type_id,
               CASE WHEN k.column_id IS NULL THEN 0 ELSE 1 END
        FROM sys.columns AS c
        LEFT JOIN sys.index_columns AS k ON k.object_id = c.object_id AND k.column_id = c.column_id AND k.key_ordinal > 0
            AND k.index_id = (
                SELECT TOP (1) i.index_id FROM sys.indexes AS i
                WHERE i.object_id = @id AND i.is_unique = 1 AND i.has_filter = 0 AND i.is_disabled = 0
                  AND i.is_hypothetical = 0
                  AND NOT EXISTS (SELECT 1 FROM sys.index_columns AS x
                                  JOIN sys.columns AS y ON y.object_id = x.object_id AND y.column_id = x.column_id
                                  WHERE x.object_id = i.object_id AND x.index_id = i.index_id AND x.key_ordinal > 0
                                    AND y.is_nullable = 1)
                ORDER BY i.is_primary_key DESC,
                         (SELECT COUNT(*) FROM sys.index_columns AS z
                          WHERE z.object_id = i.object_id AND z.index_id = i.index_id AND z.key_ordinal > 0),
                         i.index_id)
        WHERE c.object_id = @id ORDER BY c.column_id;
        """;

    const string DescribeTemporary = """
        DECLARE @id int = OBJECT_ID(N'tempdb..' + QUOTENAME(@table));
        SELECT N'', @table FROM tempdb.sys.objects AS o WHERE o.object_id = @id AND o.type = 'U';
        SELECT c.name, TYPE_NAME(c.system_type_id), c.max_length, c.precision, c.scale, c.is_nullable,
               c.is_identity, c.is_computed, c.generated_always_type, c.is_hidden, c.system_type_id, c.user_type_id,
               CASE WHEN k.column_id IS NULL THEN 0 ELSE 1 END
        FROM tempdb.sys.columns AS c
        LEFT JOIN tempdb.sys.index_columns AS k ON k.object_id = c.object_id AND k.column_id = c.column_id AND k.key_ordinal > 0
            AND k.index_id = (
                SELECT TOP (1) i.index_id FROM tempdb.sys.indexes AS i
                WHERE i.object_id = @id AND i.is_unique = 1 AND i.has_filter = 0 AND i.is_disabled = 0
                  AND i.is_hypothetical = 0
                  AND NOT EXISTS (SELECT 1 FROM tempdb.sys.index_columns AS x
                                  JOIN tempdb.sys.columns AS y ON y.object_id = x.object_id AND y.column_id = x.column_id
                                  WHERE x.object_id = i.object_id AND x.index_id = i.index_id AND x.key_ordinal > 0
                                    AND y.is_nullable = 1)
                ORDER BY i.is_primary_key DESC,
                         (SELECT COUNT(*) FROM tempdb.sys.index_columns AS z
                          WHERE z.object_id = i.object_id AND z.index_id = i.index_id AND z.key_ordinal > 0),
                         i.index_id)
        WHERE c.object_id = @id ORDER BY c.column_id;
        """;

    // The table's columns and key, or null when it is not a user table with a key.
    static async Task<(string Schema, string Table, List<EditColumn> Columns)?> Table(
        SqlConnection server, SqlTransaction? transaction, string schema, string table, bool temporary, CancellationToken token)
    {
        using var command = server.CreateCommand();
        command.Transaction = transaction;
        command.CommandTimeout = 15;
        command.CommandText = temporary ? DescribeTemporary : Describe;
        command.Parameters.Add(new SqlParameter("@schema", SqlDbType.NVarChar, 128) { Value = schema });
        command.Parameters.Add(new SqlParameter("@table", SqlDbType.NVarChar, 128) { Value = table });
        using var reader = await command.ExecuteReaderAsync(token);
        if (!await reader.ReadAsync(token)) return null;
        var found = (Schema: reader.GetString(0), Table: reader.GetString(1));
        await reader.NextResultAsync(token);
        var columns = new List<EditColumn>();
        while (await reader.ReadAsync(token))
        {
            string type = reader.IsDBNull(1) ? "" : reader.GetString(1);
            // CLR types such as hierarchyid share system type 240.
            bool supported = reader.GetByte(10) != 240 && Supported.Contains(type);
            bool fixedValue = reader.GetBoolean(6) || reader.GetBoolean(7) || reader.GetByte(8) != 0
                || reader.GetBoolean(9) || type == "timestamp";
            columns.Add(new(reader.GetString(0), type, reader.GetInt16(2), reader.GetByte(3), reader.GetByte(4),
                reader.GetBoolean(5), reader.GetInt32(12) == 1, supported && !fixedValue, supported));
        }
        // No key, or a key the grid could not compare, means no editing.
        if (!columns.Any(c => c.Key) || columns.Any(c => c.Key && !c.Comparable)) return null;
        return (found.Schema, found.Table, columns);
    }

    // After a run, confirms each candidate against the catalog. Runs only on
    // the user's explicit run and reads metadata with fixed SQL.
    public static async Task Confirm(SqlConnection server, List<EditCandidate?> candidates, List<EditSource?> editable, CancellationToken token)
    {
        var tables = new Dictionary<(string, string, string), (string Schema, string Table, List<EditColumn> Columns)?>();
        foreach (var candidate in candidates)
        {
            editable.Add(candidate == null ? null : await Source(candidate));
        }

        async Task<EditSource?> Source(EditCandidate c)
        {
            bool temporary = c.Table.StartsWith('#');
            if (c.Table.StartsWith("##")) return null;
            // Another database would need its own catalog. Only the session's database and tempdb qualify.
            if (!string.IsNullOrEmpty(c.Catalog) && !string.Equals(c.Catalog, temporary ? "tempdb" : server.Database, StringComparison.OrdinalIgnoreCase))
                return null;
            var key = (c.Catalog ?? "", c.Schema ?? "", c.Table);
            if (!tables.TryGetValue(key, out var table))
            {
                try { table = await Table(server, null, temporary ? "" : c.Schema ?? "", c.Table, temporary, token); }
                catch (SqlException) when (!token.IsCancellationRequested) { table = null; }
                tables[key] = table;
            }
            if (table is not var (schema, name, columns)) return null;
            var mapped = new EditColumn?[c.Columns.Length];
            for (int i = 0; i < c.Columns.Length; i++)
            {
                if (c.Columns[i] is not { } column) continue;
                var exact = columns.Where(m => m.Name == column).ToList();
                var match = exact.Count == 1 ? exact : columns.Where(m => string.Equals(m.Name, column, StringComparison.OrdinalIgnoreCase)).ToList();
                if (match.Count == 1) mapped[i] = match[0];
            }
            // Every key column must be in the result, once.
            foreach (var k in columns.Where(m => m.Key))
                if (mapped.Count(m => m == k) != 1) return null;
            return new(server.Database, schema, temporary ? c.Table : name, temporary, mapped);
        }
    }

    // ---- Applying changes ----

    static SqlDbType DbType(string type) => type.ToLowerInvariant() switch
    {
        "bit" => SqlDbType.Bit, "tinyint" => SqlDbType.TinyInt, "smallint" => SqlDbType.SmallInt,
        "int" => SqlDbType.Int, "bigint" => SqlDbType.BigInt, "decimal" or "numeric" => SqlDbType.Decimal,
        "money" => SqlDbType.Money, "smallmoney" => SqlDbType.SmallMoney, "float" => SqlDbType.Float,
        "real" => SqlDbType.Real, "date" => SqlDbType.Date, "datetime" => SqlDbType.DateTime,
        "datetime2" => SqlDbType.DateTime2, "smalldatetime" => SqlDbType.SmallDateTime,
        "datetimeoffset" => SqlDbType.DateTimeOffset, "time" => SqlDbType.Time, "char" => SqlDbType.Char,
        "varchar" => SqlDbType.VarChar, "nchar" => SqlDbType.NChar, "nvarchar" => SqlDbType.NVarChar,
        "binary" => SqlDbType.Binary, "varbinary" => SqlDbType.VarBinary, "timestamp" => SqlDbType.Binary,
        "uniqueidentifier" => SqlDbType.UniqueIdentifier,
        _ => throw new InvalidOperationException("Unsupported type " + type)
    };

    // A parameter typed like the column, with the value converted from the grid's text.
    public static SqlParameter Parameter(string name, EditColumn column, string? text)
    {
        var p = new SqlParameter(name, DbType(column.Type));
        switch (p.SqlDbType)
        {
            case SqlDbType.Char or SqlDbType.VarChar or SqlDbType.Binary or SqlDbType.VarBinary:
                p.Size = column.MaxLength;
                break;
            case SqlDbType.NChar or SqlDbType.NVarChar:
                p.Size = column.MaxLength < 0 ? -1 : column.MaxLength / 2;
                break;
            case SqlDbType.Decimal:
                p.Precision = (byte)column.Precision;
                p.Scale = (byte)column.Scale;
                break;
            case SqlDbType.DateTime2 or SqlDbType.Time or SqlDbType.DateTimeOffset:
                p.Scale = (byte)column.Scale;
                break;
        }
        p.Value = text == null ? DBNull.Value : Convert(p.SqlDbType, text);
        return p;
    }

    static readonly string[] DateFormats =
    [
        "yyyy-MM-dd HH:mm:ss.FFFFFFF", "yyyy-MM-dd HH:mm:ss", "yyyy-MM-dd HH:mm", "yyyy-MM-dd",
        "yyyy-MM-ddTHH:mm:ss.FFFFFFF", "yyyy-MM-ddTHH:mm:ss", "yyyy-MM-ddTHH:mm"
    ];

    static object Convert(SqlDbType type, string text)
    {
        var invariant = CultureInfo.InvariantCulture;
        var t = text.Trim();
        return type switch
        {
            SqlDbType.Bit => t.ToLowerInvariant() switch
            {
                "true" or "1" => true,
                "false" or "0" => false,
                _ => throw new FormatException()
            },
            SqlDbType.TinyInt => byte.Parse(t, NumberStyles.Integer, invariant),
            SqlDbType.SmallInt => short.Parse(t, NumberStyles.Integer, invariant),
            SqlDbType.Int => int.Parse(t, NumberStyles.Integer, invariant),
            SqlDbType.BigInt => long.Parse(t, NumberStyles.Integer, invariant),
            // SqlDecimal keeps all 38 digits, beyond System.Decimal.
            SqlDbType.Decimal => SqlDecimal.Parse(t),
            SqlDbType.Money or SqlDbType.SmallMoney => decimal.Parse(t, NumberStyles.Number, invariant),
            SqlDbType.Float => double.Parse(t, NumberStyles.Float, invariant),
            SqlDbType.Real => float.Parse(t, NumberStyles.Float, invariant),
            SqlDbType.Date or SqlDbType.DateTime or SqlDbType.DateTime2 or SqlDbType.SmallDateTime =>
                DateTime.ParseExact(t, DateFormats, invariant, DateTimeStyles.None),
            SqlDbType.DateTimeOffset => DateTimeOffset.Parse(t, invariant, DateTimeStyles.RoundtripKind),
            SqlDbType.Time => TimeSpan.Parse(t, invariant),
            SqlDbType.UniqueIdentifier => Guid.Parse(t),
            SqlDbType.Binary or SqlDbType.VarBinary => t.StartsWith("0x", StringComparison.OrdinalIgnoreCase)
                ? System.Convert.FromHexString(t[2..]) : throw new FormatException(),
            // Text keeps every character, spaces included.
            _ => text
        };
    }

    // How a value reads in the change script: never part of the executed SQL.
    public static string Literal(EditColumn column, string? value)
    {
        if (value == null) return "NULL";
        return column.Type.ToLowerInvariant() switch
        {
            "nchar" or "nvarchar" => "N'" + value.Replace("'", "''") + "'",
            "char" or "varchar" or "date" or "datetime" or "datetime2" or "smalldatetime" or "datetimeoffset"
                or "time" or "uniqueidentifier" => "'" + value.Replace("'", "''") + "'",
            _ => value
        };
    }

    // One statement and its parameters. Identifiers are bracket-quoted and every
    // value is a parameter. SET @rows reads the count even under SET NOCOUNT ON.
    public sealed record Statement(string Text, List<(string Name, EditColumn Column, string? Value)> Parameters);

    public static Statement Build(string target, EditChange change, Func<string, EditColumn> column)
    {
        // Parameters are named and listed in the order they appear in the text.
        var parameters = new List<(string, EditColumn, string?)>();
        string Add(string prefix, EditValue v)
        {
            var name = $"@{prefix}{parameters.Count(p => p.Item1.StartsWith("@" + prefix, StringComparison.Ordinal)) + 1}";
            parameters.Add((name, column(v.Column), v.Value));
            return name;
        }
        string Where()
        {
            var terms = new List<string>();
            foreach (var k in change.Key ?? []) terms.Add($"{Quote(k.Column)} = {Add("k", k)}");
            foreach (var o in change.Check ?? [])
                terms.Add(o.Value == null ? $"{Quote(o.Column)} IS NULL" : $"{Quote(o.Column)} = {Add("o", o)}");
            return string.Join(" AND ", terms);
        }
        var set = change.Set ?? [];
        string text;
        switch (change.Kind)
        {
            case "update":
                var assignments = string.Join(", ", set.Select(s => $"{Quote(s.Column)} = {Add("v", s)}"));
                text = $"UPDATE {target} SET {assignments} WHERE {Where()};";
                break;
            case "delete":
                text = $"DELETE FROM {target} WHERE {Where()};";
                break;
            case "insert" when set.Length > 0:
                var names = string.Join(", ", set.Select(s => Quote(s.Column)));
                text = $"INSERT INTO {target} ({names}) VALUES (" + string.Join(", ", set.Select(s => Add("v", s))) + ");";
                break;
            case "insert":
                text = $"INSERT INTO {target} DEFAULT VALUES;";
                break;
            default:
                throw new InvalidOperationException("Unknown change.");
        }
        return new(text, parameters);
    }

    // The statements as a readable script for the query history.
    public static string Script(string target, IReadOnlyList<Statement> statements, Func<string, string, string> t)
    {
        var text = new StringBuilder();
        text.Append(statements.Count == 1
            ? t($"-- Edit data · {target} · 1 change in one transaction\n", $"-- Editar datos · {target} · 1 cambio en una transacción\n")
            : t($"-- Edit data · {target} · {statements.Count} changes in one transaction\n",
                $"-- Editar datos · {target} · {statements.Count} cambios en una transacción\n"));
        foreach (var s in statements)
        {
            text.Append(s.Text).Append('\n');
            if (s.Parameters.Count > 0)
                text.Append("--   ").Append(string.Join(", ", s.Parameters.Select(p => $"{p.Name} = {Literal(p.Column, p.Value)}"))).Append('\n');
        }
        return text.ToString().TrimEnd('\n');
    }

    // Checks every change against the table's current metadata, then runs all
    // of them in one transaction. Any statement that does not affect exactly
    // one row rolls everything back.
    public static async Task<string> Apply(SqlConnection server, Request request, Reply reply,
        Func<string, string, string> t, CancellationToken token)
    {
        var changes = request.Changes ?? [];
        string table = request.Name ?? "", schema = request.Schema ?? "";
        bool temporary = table.StartsWith('#');
        if (changes.Length == 0 || changes.Length > MaxChanges || table.Length == 0)
            throw new ArgumentException(t("There are no changes to apply.", "No hay cambios que aplicar."));
        if (!temporary && !string.Equals(server.Database, request.Database, StringComparison.Ordinal))
            throw new InvalidOperationException(t(
                $"The session now uses {server.Database}, not {request.Database}, where these rows were loaded. Nothing was applied.",
                $"La sesión ahora usa {server.Database}, no {request.Database}, donde se cargaron estas filas. No se aplicó nada."));
        using (var count = server.CreateCommand())
        {
            count.CommandTimeout = 5;
            count.CommandText = "SELECT @@TRANCOUNT";
            if (System.Convert.ToInt32(await count.ExecuteScalarAsync(token), CultureInfo.InvariantCulture) > 0)
                throw new InvalidOperationException(t(
                    "The session has an open transaction. Commit or roll it back, then apply the changes in their own transaction.",
                    "La sesión tiene una transacción abierta. Confírmala o reviértela y aplica los cambios en su propia transacción."));
        }
        var described = await Table(server, null, temporary ? "" : schema, table, temporary, token)
            ?? throw new InvalidOperationException(t(
                "The table no longer exists or no longer has a primary or unique key. Nothing was applied.",
                "La tabla ya no existe o ya no tiene una clave primaria o única. No se aplicó nada."));
        var columns = described.Columns;
        string target = Target(described.Schema, temporary ? table : described.Table, temporary);
        var keys = columns.Where(c => c.Key).Select(c => c.Name).ToHashSet(StringComparer.Ordinal);
        EditColumn Column(string name) => columns.SingleOrDefault(c => c.Name == name)
            ?? throw new InvalidOperationException(t($"The table has no column {Quote(name)}.", $"La tabla no tiene la columna {Quote(name)}."));
        // Validate everything before anything runs.
        var statements = new List<Statement>();
        for (int i = 0; i < changes.Length; i++)
        {
            var change = changes[i];
            string where = t($"Row {change.Row + 1}", $"Fila {change.Row + 1}");
            bool insert = change.Kind == "insert";
            var key = change.Key ?? [];
            if (!insert && (key.Length != keys.Count || key.Any(k => !keys.Contains(k.Column) || k.Value == null)
                || key.Select(k => k.Column).Distinct().Count() != key.Length))
                throw new InvalidOperationException($"{where}: " + t("the change does not name the table's key.", "el cambio no indica la clave de la tabla."));
            foreach (var s in change.Set ?? [])
            {
                var c = Column(s.Column);
                if (!c.Writable || !insert && c.Key)
                    throw new InvalidOperationException($"{where}: " + t($"{Quote(c.Name)} cannot be changed.", $"{Quote(c.Name)} no se puede cambiar."));
                if (s.Value == null && !c.Nullable)
                    throw new InvalidOperationException($"{where}: " + t($"{Quote(c.Name)} does not allow NULL.", $"{Quote(c.Name)} no admite NULL."));
            }
            foreach (var o in change.Check ?? [])
                if (!Column(o.Column).Comparable)
                    throw new InvalidOperationException($"{where}: " + t($"{Quote(o.Column)} cannot be compared.", $"{Quote(o.Column)} no se puede comparar."));
            if (change.Kind == "update" && change.Set is not { Length: > 0 })
                throw new InvalidOperationException($"{where}: " + t("the update changes nothing.", "la actualización no cambia nada."));
            var statement = Build(target, change, Column);
            foreach (var p in statement.Parameters)
            {
                try { Parameter(p.Name, p.Column, p.Value); }
                catch (Exception e) when (e is FormatException or OverflowException or ArgumentException)
                {
                    throw new InvalidOperationException($"{where}: " + t($"{Literal(p.Column, p.Value)} is not a valid {p.Column.Type} for {Quote(p.Column.Name)}.",
                        $"{Literal(p.Column, p.Value)} no es un {p.Column.Type} válido para {Quote(p.Column.Name)}."));
                }
            }
            statements.Add(statement);
        }
        reply.Script = Script(target, statements, t);
        using var transaction = (SqlTransaction)await server.BeginTransactionAsync(token);
        async Task RollBack()
        {
            // Under XACT_ABORT the server may have rolled back already.
            try { await transaction.RollbackAsync(CancellationToken.None); }
            catch (Exception e) when (e is InvalidOperationException or SqlException) { }
        }
        long total = 0;
        for (int i = 0; i < statements.Count; i++)
        {
            var s = statements[i];
            using var command = server.CreateCommand();
            command.Transaction = transaction;
            command.CommandTimeout = 30;
            command.CommandText = s.Text + " SET @rows = @@ROWCOUNT;";
            foreach (var p in s.Parameters) command.Parameters.Add(Parameter(p.Name, p.Column, p.Value));
            var rows = command.Parameters.Add(new SqlParameter("@rows", SqlDbType.Int) { Direction = ParameterDirection.Output });
            try { await command.ExecuteNonQueryAsync(token); }
            catch (SqlException e) when (!token.IsCancellationRequested)
            {
                await RollBack();
                reply.Conflict = new(i, changes[i].Row, -1);
                throw new InvalidOperationException(t($"Row {changes[i].Row + 1}: ", $"Fila {changes[i].Row + 1}: ") + e.Message
                    + t(" Nothing was applied.", " No se aplicó nada."));
            }
            int affected = rows.Value is int n ? n : -1;
            if (Outcome(affected, changes[i], t) is { } problem)
            {
                await RollBack();
                reply.Conflict = new(i, changes[i].Row, affected);
                throw new InvalidOperationException(problem);
            }
            total += affected;
        }
        await transaction.CommitAsync(token);
        reply.Affected = total;
        return statements.Count == 1
            ? t("1 change applied in one transaction.", "1 cambio aplicado en una transacción.")
            : t($"{statements.Count} changes applied in one transaction.", $"{statements.Count} cambios aplicados en una transacción.");
    }

    // Every statement must affect exactly one row. Anything else rolls the
    // whole apply back: zero rows means the row changed since it was loaded,
    // more than one means the key did not identify a single row.
    public static string? Outcome(int affected, EditChange change, Func<string, string, string> t)
    {
        if (affected == 1) return null;
        string kind = change.Kind.ToUpperInvariant(), row = t($"Row {change.Row + 1}", $"La fila {change.Row + 1}");
        return affected == 0
            ? t($"{row} changed or was deleted since it was loaded, so its {kind} matched no row. Nothing was applied.",
                $"{row} cambió o se eliminó desde que se cargó, así que su {kind} no encontró ninguna fila. No se aplicó nada.")
            : t($"{row}: the {kind} matched {affected} rows instead of one. Nothing was applied.",
                $"{row}: el {kind} afectó a {affected} filas en lugar de una. No se aplicó nada.");
    }

    public static void Check()
    {
        static void Expect(string name, bool ok)
        {
            if (!ok) throw new InvalidDataException("Grid editing check failed: " + name);
        }
        // Browse metadata only where its SET prefix can't break the batch.
        foreach (var sql in new[] { "SELECT 1", " /* a /* b */ */ -- c\nwith c as (select 1 a) select a from c", "SET NOCOUNT ON; SELECT 1;" })
            Expect("browse: " + sql, Browsable(sql));
        foreach (var sql in new[] { "CREATE PROCEDURE #p AS SELECT 1", "/* c */ -- x\n create view v as select 1 a", "ALTER VIEW v AS SELECT 1 a",
                     "create or alter function f() returns table as return select 1 a", "UPDATE t SET a = 1", "" })
            Expect("no browse: " + sql, !Browsable(sql));
        var id = new EditColumn("Id", "int", 4, 10, 0, false, true, false, true);
        var odd = new EditColumn("a]b", "nvarchar", 40, 0, 0, true, false, true, true);
        var code = new EditColumn("Code", "varchar", 10, 0, 0, false, false, true, true);
        var columns = new[] { id, odd, code };
        EditColumn Find(string name) => columns.Single(c => c.Name == name);
        string target = Target("dbo", "Or]ders", false);
        Expect("target", target == "[dbo].[Or]]ders]" && Target("", "#t", true) == "[#t]");
        var update = Build(target, new("update", 2, [new("Id", "7")], [new("a]b", "O'Brien")], [new("a]b", null), new("Code", "X'1")]), Find);
        Expect("update", update.Text == "UPDATE [dbo].[Or]]ders] SET [a]]b] = @v1 WHERE [Id] = @k1 AND [a]]b] IS NULL AND [Code] = @o1;");
        Expect("update parameters", update.Parameters.Select(p => p.Name).SequenceEqual(["@v1", "@k1", "@o1"]));
        var delete = Build(target, new("delete", 0, [new("Id", "1")], null, [new("Code", "A")]), Find);
        Expect("delete", delete.Text == "DELETE FROM [dbo].[Or]]ders] WHERE [Id] = @k1 AND [Code] = @o1;");
        var insert = Build(target, new("insert", 5, null, [new("a]b", null), new("Code", "B")], null), Find);
        Expect("insert", insert.Text == "INSERT INTO [dbo].[Or]]ders] ([a]]b], [Code]) VALUES (@v1, @v2);");
        Expect("default values", Build(target, new("insert", 5, null, [], null), Find).Text == "INSERT INTO [dbo].[Or]]ders] DEFAULT VALUES;");
        var script = Script(target, [update], (en, _) => en);
        Expect("script", script == "-- Edit data · [dbo].[Or]]ders] · 1 change in one transaction\n"
            + "UPDATE [dbo].[Or]]ders] SET [a]]b] = @v1 WHERE [Id] = @k1 AND [a]]b] IS NULL AND [Code] = @o1;\n"
            + "--   @v1 = N'O''Brien', @k1 = 7, @o1 = 'X''1'");
        // Values become typed parameters, never text in the SQL.
        Expect("int", Parameter("@k1", id, " 42 ") is { SqlDbType: SqlDbType.Int, Value: 42 });
        Expect("null", Parameter("@v1", odd, null).Value == DBNull.Value);
        Expect("nvarchar size", Parameter("@v1", odd, "x") is { SqlDbType: SqlDbType.NVarChar, Size: 20, Value: "x" });
        var big = new EditColumn("Amount", "decimal", 17, 38, 2, true, false, true, true);
        Expect("decimal", Parameter("@v1", big, "123456789012345678901234567890123456.78").Value is SqlDecimal d && d.ToString() == "123456789012345678901234567890123456.78");
        var when = new EditColumn("When", "datetime2", 8, 27, 7, true, false, true, true);
        Expect("datetime2", Parameter("@v1", when, "2026-12-20 10:30:00.1234567").Value is DateTime w && w.Ticks % 10_000_000 == 1_234_567);
        var flag = new EditColumn("Flag", "bit", 1, 1, 0, true, false, true, true);
        Expect("bit", Parameter("@v1", flag, "True").Value is true && Parameter("@v1", flag, "0").Value is false);
        // Exactly one row or the whole apply rolls back.
        var change = new EditChange("update", 6, null, null, null);
        Expect("one row", Outcome(1, change, (en, _) => en) == null);
        Expect("no row", Outcome(0, change, (en, _) => en)!.StartsWith("Row 7 changed or was deleted since it was loaded"));
        Expect("two rows", Outcome(2, change, (en, _) => en) == "Row 7: the UPDATE matched 2 rows instead of one. Nothing was applied.");
        Expect("unknown count", Outcome(-1, change, (en, _) => en) != null);
        foreach (var (column, bad) in new[] { (id, "1.5"), (id, "x"), (flag, "yes"), (when, "tomorrow"), (big, "1e400") })
        {
            bool failed = false;
            try { Parameter("@v1", column, bad); }
            catch (Exception e) when (e is FormatException or OverflowException) { failed = true; }
            Expect("rejects " + bad, failed);
        }
    }
}
