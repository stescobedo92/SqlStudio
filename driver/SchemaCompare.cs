using System.Data;
using Microsoft.Data.SqlClient;

// Schema compare reads one database, or one schema of it, with fixed catalog
// SQL against sys.* views. The database and schema names travel only as
// parameters: the database through QUOTENAME and sp_executesql, so its name
// is never part of any statement text. Each read is one autocommit SELECT:
// nothing here changes the database or holds a transaction.
static class SchemaModel
{
    // About this many tables, views, functions, procedures and triggers.
    public const int MaxObjects = 5000;
    const int MaxDefinitionChars = 32 * 1024 * 1024;

    public sealed record Identity(string Seed, string Increment);
    public sealed record Computed(string Definition, bool Persisted);
    public sealed record Constraint(string Name, bool SystemNamed, string Definition);
    public sealed record IndexColumn(string Name, bool Descending);
    public sealed record Column(string Name, string TypeName, string? TypeSchema, int Length, byte Precision,
        byte Scale, bool Nullable, Identity? Identity, Computed? Computed, Constraint? Default);
    public sealed record Key(string Name, bool SystemNamed, bool Primary, bool Clustered, List<IndexColumn> Columns);
    public sealed record TableIndex(string Name, string Kind, bool Unique, List<IndexColumn> Columns,
        List<string> Included, string? Filter);
    public sealed record ForeignKey(string Name, bool SystemNamed, List<string> Columns, string ReferencesSchema,
        string ReferencesTable, List<string> References, string OnDelete, string OnUpdate);
    public sealed record Reference(string Schema, string Name);

    public sealed class Table(string schema, string name)
    {
        public string Schema { get; } = schema;
        public string Name { get; } = name;
        public List<Column> Columns { get; } = [];
        public List<Key> Keys { get; } = [];
        public List<TableIndex> Indexes { get; } = [];
        public List<ForeignKey> ForeignKeys { get; } = [];
        public List<Constraint> Checks { get; } = [];
    }

    public sealed class Module(string schema, string name, string kind, string? definition, string? parent)
    {
        public string Schema { get; } = schema;
        public string Name { get; } = name;
        public string Kind { get; } = kind;
        public string? Definition { get; } = definition;
        public string? Parent { get; } = parent;
        public List<Reference> References { get; } = [];
    }

    public sealed class Model
    {
        public List<string> Schemas { get; } = [];
        public List<Table> Tables { get; } = [];
        public List<Module> Modules { get; } = [];
    }

    // Runs one fixed statement in the chosen database. sp_executesql takes the
    // database from the procedure's three-part name, which QUOTENAME builds
    // from the parameter. A name longer than 128 characters yields NULL.
    const string InDatabase = """
        DECLARE @procedure nvarchar(300) = QUOTENAME(@database) + N'.sys.sp_executesql';
        IF @procedure IS NULL THROW 50000, N'Invalid database name.', 1;
        EXEC @procedure @statement, N'@schema sysname', @schema = @schema;
        """;

    const string Scope = "(@schema IS NULL OR SCHEMA_NAME(o.schema_id) = @schema)";

    const string CountObjects = $"""
        SELECT COUNT_BIG(*) FROM sys.objects AS o
        WHERE o.is_ms_shipped = 0 AND o.type IN ('U','V','P','FN','IF','TF','TR') AND {Scope};
        """;

    const string Schemas = """
        SELECT s.name FROM sys.schemas AS s
        WHERE s.schema_id NOT IN (1, 2, 3, 4) AND s.schema_id NOT BETWEEN 16384 AND 16399
          AND (@schema IS NULL OR s.name = @schema)
        ORDER BY s.name;
        """;

    const string Tables = $"""
        SELECT SCHEMA_NAME(o.schema_id), o.name FROM sys.tables AS o
        WHERE o.is_ms_shipped = 0 AND {Scope}
        ORDER BY 1, 2;
        """;

    const string Columns = $"""
        SELECT SCHEMA_NAME(o.schema_id), o.name, c.name, TYPE_NAME(c.user_type_id),
               CASE WHEN ty.is_user_defined = 1 THEN SCHEMA_NAME(ty.schema_id) END,
               TYPE_NAME(c.system_type_id), c.max_length, c.precision, c.scale, c.is_nullable,
               c.is_identity, CONVERT(nvarchar(40), ic.seed_value), CONVERT(nvarchar(40), ic.increment_value),
               c.is_computed, cc.definition, cc.is_persisted, dc.name, dc.is_system_named, dc.definition
        FROM sys.tables AS o
        JOIN sys.columns AS c ON c.object_id = o.object_id
        JOIN sys.types AS ty ON ty.user_type_id = c.user_type_id
        LEFT JOIN sys.identity_columns AS ic ON ic.object_id = c.object_id AND ic.column_id = c.column_id
        LEFT JOIN sys.computed_columns AS cc ON cc.object_id = c.object_id AND cc.column_id = c.column_id
        LEFT JOIN sys.default_constraints AS dc ON dc.object_id = c.default_object_id
        WHERE o.is_ms_shipped = 0 AND {Scope}
        ORDER BY 1, 2, c.column_id;
        """;

    const string Keys = $"""
        SELECT SCHEMA_NAME(o.schema_id), o.name, k.name, k.is_system_named,
               CASE k.type WHEN 'PK' THEN 1 ELSE 0 END, CASE i.type WHEN 1 THEN 1 ELSE 0 END,
               col.name, ic.is_descending_key
        FROM sys.key_constraints AS k
        JOIN sys.tables AS o ON o.object_id = k.parent_object_id
        JOIN sys.indexes AS i ON i.object_id = k.parent_object_id AND i.index_id = k.unique_index_id
        JOIN sys.index_columns AS ic ON ic.object_id = i.object_id AND ic.index_id = i.index_id AND ic.key_ordinal > 0
        JOIN sys.columns AS col ON col.object_id = ic.object_id AND col.column_id = ic.column_id
        WHERE o.is_ms_shipped = 0 AND {Scope}
        ORDER BY 1, 2, 3, ic.key_ordinal;
        """;

    const string Indexes = $"""
        SELECT SCHEMA_NAME(o.schema_id), o.name, i.name, i.type_desc, i.is_unique, i.filter_definition,
               col.name, ic.is_descending_key, ic.is_included_column
        FROM sys.indexes AS i
        JOIN sys.tables AS o ON o.object_id = i.object_id
        JOIN sys.index_columns AS ic ON ic.object_id = i.object_id AND ic.index_id = i.index_id
        JOIN sys.columns AS col ON col.object_id = ic.object_id AND col.column_id = ic.column_id
        WHERE i.type > 0 AND i.is_primary_key = 0 AND i.is_unique_constraint = 0 AND i.is_hypothetical = 0
          AND (ic.key_ordinal > 0 OR ic.is_included_column = 1) AND o.is_ms_shipped = 0 AND {Scope}
        ORDER BY 1, 2, 3, ic.is_included_column, ic.key_ordinal, ic.index_column_id;
        """;

    const string ForeignKeys = $"""
        SELECT SCHEMA_NAME(o.schema_id), o.name, f.name, f.is_system_named, SCHEMA_NAME(r.schema_id), r.name,
               f.delete_referential_action_desc, f.update_referential_action_desc, pc.name, rc.name
        FROM sys.foreign_keys AS f
        JOIN sys.tables AS o ON o.object_id = f.parent_object_id
        JOIN sys.objects AS r ON r.object_id = f.referenced_object_id
        JOIN sys.foreign_key_columns AS fc ON fc.constraint_object_id = f.object_id
        JOIN sys.columns AS pc ON pc.object_id = fc.parent_object_id AND pc.column_id = fc.parent_column_id
        JOIN sys.columns AS rc ON rc.object_id = fc.referenced_object_id AND rc.column_id = fc.referenced_column_id
        WHERE o.is_ms_shipped = 0 AND {Scope}
        ORDER BY 1, 2, 3, fc.constraint_column_id;
        """;

    const string Checks = $"""
        SELECT SCHEMA_NAME(o.schema_id), o.name, k.name, k.is_system_named, k.definition
        FROM sys.check_constraints AS k
        JOIN sys.tables AS o ON o.object_id = k.parent_object_id
        WHERE o.is_ms_shipped = 0 AND {Scope}
        ORDER BY 1, 2, 3;
        """;

    // DML triggers belong to their table's schema. sql_modules has no row for
    // an object whose definition the login cannot see or that is encrypted.
    const string Modules = $"""
        SELECT SCHEMA_NAME(o.schema_id), o.name, o.type, m.definition, OBJECT_NAME(o.parent_object_id)
        FROM sys.objects AS o
        LEFT JOIN sys.sql_modules AS m ON m.object_id = o.object_id
        WHERE o.is_ms_shipped = 0 AND o.type IN ('V','P','FN','IF','TF','TR') AND {Scope}
        ORDER BY 1, 2;
        """;

    const string Dependencies = $"""
        SELECT DISTINCT SCHEMA_NAME(o.schema_id), o.name,
               OBJECT_SCHEMA_NAME(d.referenced_id), OBJECT_NAME(d.referenced_id)
        FROM sys.sql_expression_dependencies AS d
        JOIN sys.objects AS o ON o.object_id = d.referencing_id
        WHERE d.referenced_id IS NOT NULL AND o.is_ms_shipped = 0
          AND o.type IN ('V','P','FN','IF','TF','TR') AND {Scope};
        """;

    static string? Text(SqlDataReader r, int i) => r.IsDBNull(i) ? null : r.GetString(i);
    static bool Flag(SqlDataReader r, int i) => !r.IsDBNull(i) && Convert.ToBoolean(r.GetValue(i));

    // One catalog statement in the chosen database. `read` sees each row.
    static async Task Each(SqlConnection db, string database, string? schema, string statement,
        Action<SqlDataReader> read, CancellationToken token)
    {
        using var command = db.CreateCommand();
        command.CommandTimeout = 120;
        command.CommandText = InDatabase;
        command.Parameters.Add(new SqlParameter("@database", SqlDbType.NVarChar, 128) { Value = database });
        command.Parameters.Add(new SqlParameter("@statement", SqlDbType.NVarChar, -1) { Value = statement });
        command.Parameters.Add(new SqlParameter("@schema", SqlDbType.NVarChar, 128) { Value = (object?)schema ?? DBNull.Value });
        using var reader = await command.ExecuteReaderAsync(token);
        while (await reader.ReadAsync(token)) read(reader);
    }

    static string Kind(string type) => type.Trim() switch
    {
        "V" => "view",
        "P" => "procedure",
        "TR" => "trigger",
        _ => "function",
    };

    /// <summary>The schema model of one database, or of one schema in it.</summary>
    public static async Task<Model> Read(SqlConnection db, Request r, Action<string> step,
        Func<string, string, string> t, CancellationToken token)
    {
        var database = r.Database?.Trim() ?? "";
        if (database.Length is 0 or > 128 || database.Any(char.IsControl))
            throw new ArgumentException(t("Invalid database name.", "Nombre de base de datos no válido."));
        var schema = string.IsNullOrWhiteSpace(r.Schema) ? null : r.Schema.Trim();
        if (schema is { Length: > 128 } || schema?.Any(char.IsControl) == true)
            throw new ArgumentException(t("Invalid schema name.", "Nombre de esquema no válido."));
        var model = new Model();
        Task Run(string label, string statement, Action<SqlDataReader> read)
        {
            step(label);
            return Each(db, database, schema, statement, read, token);
        }

        long count = 0;
        await Run("objects", CountObjects, row => count = row.GetInt64(0));
        if (count > MaxObjects)
            throw new InvalidOperationException(string.Format(t(
                "This scope has {0:N0} objects. Schema compare reads up to {1:N0}: choose one schema.",
                "Este ámbito tiene {0:N0} objetos. La comparación lee hasta {1:N0}: elige un esquema."), count, MaxObjects));

        await Run("schemas", Schemas, row => model.Schemas.Add(row.GetString(0)));
        var tables = new Dictionary<(string, string), Table>();
        await Run("tables", Tables, row =>
        {
            var table = new Table(row.GetString(0), row.GetString(1));
            tables[(table.Schema, table.Name)] = table;
            model.Tables.Add(table);
        });
        Table? Of(SqlDataReader row) => tables.GetValueOrDefault((row.GetString(0), row.GetString(1)));

        await Run("columns", Columns, row =>
        {
            if (Of(row) is not { } table) return;
            var system = row.GetString(5);
            int length = row.GetInt16(6);
            // Character lengths for nchar and nvarchar, which store two bytes each.
            if (length > 0 && system is "nchar" or "nvarchar") length /= 2;
            var identity = Flag(row, 10) ? new Identity(Text(row, 11) ?? "1", Text(row, 12) ?? "1") : null;
            var computed = Flag(row, 13) ? new Computed(Text(row, 14) ?? "", Flag(row, 15)) : null;
            var @default = Text(row, 16) is { } name ? new Constraint(name, Flag(row, 17), Text(row, 18) ?? "") : null;
            table.Columns.Add(new Column(row.GetString(2), row.GetString(3), Text(row, 4), length,
                row.GetByte(7), row.GetByte(8), Flag(row, 9), identity, computed, @default));
        });
        await Run("keys", Keys, row =>
        {
            if (Of(row) is not { } table) return;
            var name = row.GetString(2);
            if (table.Keys.LastOrDefault() is not { } key || key.Name != name)
                table.Keys.Add(key = new Key(name, Flag(row, 3), row.GetInt32(4) == 1, row.GetInt32(5) == 1, []));
            key.Columns.Add(new IndexColumn(row.GetString(6), Flag(row, 7)));
        });
        await Run("indexes", Indexes, row =>
        {
            if (Of(row) is not { } table) return;
            var name = row.GetString(2);
            if (table.Indexes.LastOrDefault() is not { } index || index.Name != name)
                table.Indexes.Add(index = new TableIndex(name, row.GetString(3), Flag(row, 4), [], [], Text(row, 5)));
            if (Flag(row, 8)) index.Included.Add(row.GetString(6));
            else index.Columns.Add(new IndexColumn(row.GetString(6), Flag(row, 7)));
        });
        await Run("foreign keys", ForeignKeys, row =>
        {
            if (Of(row) is not { } table) return;
            var name = row.GetString(2);
            if (table.ForeignKeys.LastOrDefault() is not { } key || key.Name != name)
                table.ForeignKeys.Add(key = new ForeignKey(name, Flag(row, 3), [], row.GetString(4), row.GetString(5),
                    [], row.GetString(6), row.GetString(7)));
            key.Columns.Add(row.GetString(8));
            key.References.Add(row.GetString(9));
        });
        await Run("checks", Checks, row =>
        {
            if (Of(row) is { } table)
                table.Checks.Add(new Constraint(row.GetString(2), Flag(row, 3), Text(row, 4) ?? ""));
        });
        long budget = MaxDefinitionChars;
        var modules = new Dictionary<(string, string), Module>();
        await Run("modules", Modules, row =>
        {
            var definition = Text(row, 3);
            budget -= definition?.Length ?? 0;
            if (budget < 0)
                throw new InvalidOperationException(t("The definitions exceed 32 MB. Choose one schema.",
                    "Las definiciones superan 32 MB. Elige un esquema."));
            var module = new Module(row.GetString(0), row.GetString(1), Kind(row.GetString(2)), definition, Text(row, 4));
            modules[(module.Schema, module.Name)] = module;
            model.Modules.Add(module);
        });
        await Run("dependencies", Dependencies, row =>
        {
            if (modules.GetValueOrDefault((row.GetString(0), row.GetString(1))) is { } module
                && Text(row, 2) is { } schema && Text(row, 3) is { } name)
                module.References.Add(new Reference(schema, name));
        });
        return model;
    }
}
