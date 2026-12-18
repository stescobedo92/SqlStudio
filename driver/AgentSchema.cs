using System.Data.Common;
using System.Text.Json;
using System.Text.RegularExpressions;
using Microsoft.Data.SqlClient;
using Microsoft.Data.Sqlite;

// Each task resolves names on its original open connection. Catalog text is
// data, including identifiers that happen to look like instructions or SQL.
sealed class AgentSchema(DbConnection db, Action<string, string> trace)
{
    readonly List<DbObject> catalog = [];
    readonly Dictionary<DbObject, string> inspected = [];
    public string[] Matches { get; private set; } = [];
    public DbObject? Active { get; private set; }
    public IEnumerable<string> Descriptions => inspected.Values.Reverse();
    static string Name(DbObject o) => o.Schema + "." + o.Name;
    static string Normalize(string text) => text.Replace("[", "").Replace("]", "").Replace("\"", "");
    static bool Same(string a, string b) => string.Equals(a, b, StringComparison.OrdinalIgnoreCase);
    // Resolve only physical sources in the current catalog. A local CTE alias
    // must never be treated as a separate table or an external lookup.
    public async Task<bool> EnsureSources(HashSet<(string Schema, string Name)> sources, CancellationToken token)
    {
        if (sources.Count > 16) return false;
        foreach (var (owner, name) in sources)
        {
            var matches = catalog.Where(o => Same(o.Schema, owner) && Same(o.Name, name)).Take(2).ToArray();
            var item = matches.Length == 1 ? matches[0] : matches.FirstOrDefault(o => o.Schema == owner && o.Name == name);
            if (item == null) return false;
            if (!inspected.ContainsKey(item)) await Inspect(item, token);
            if (!inspected.ContainsKey(item)) return false;
        }
        return true;
    }

    DbCommand Command(string sql, params (string, string)[] args)
    {
        var cmd = db.CreateCommand();
        cmd.CommandText = sql;
        cmd.CommandTimeout = 12;
        foreach (var (key, value) in args)
        {
            var p = cmd.CreateParameter();
            p.ParameterName = key;
            p.Value = value;
            cmd.Parameters.Add(p);
        }
        return cmd;
    }

    public async Task Load(Request request, CancellationToken token)
    {
        trace("catalog", db.Database);
        using var cmd = Command(db is SqliteConnection
            ? "SELECT 'main', name, type FROM main.sqlite_schema WHERE type IN ('table','view') AND name NOT LIKE 'sqlite_%' ORDER BY name"
            : """
              SELECT SCHEMA_NAME(schema_id), name, CASE type WHEN 'V' THEN 'view' ELSE 'table' END
              FROM sys.objects WHERE type IN ('U','V') AND is_ms_shipped=0 ORDER BY 1,2
              """);
        using (var reader = await cmd.ExecuteReaderAsync(token))
            while (await reader.ReadAsync(token))
                catalog.Add(new(reader.GetString(0), reader.GetString(1), reader.GetString(2)));

        Active = catalog.Find(o => o.Schema == request.Schema && o.Name == request.Name);
        var last = Normalize(request.Messages![^1].Content);
        var recent = Normalize(string.Join("\n", request.Messages.SkipLast(1).TakeLast(4)
            .Select(m => m.Content)) + "\n" + request.Context);
        // Match whole identifiers. A short table name such as "id" must not
        // match a substring of every word in a long conversation.
        static HashSet<string> Tokens(string text) => Regex.Matches(text, @"[\p{L}\p{N}_$#]+(?:\.[\p{L}\p{N}_$#]+)?")
            .Select(m => m.Value).ToHashSet(StringComparer.OrdinalIgnoreCase);
        var explicitNames = Tokens(last);
        var previous = Tokens(recent);
        var words = explicitNames.SelectMany(n => n.Split('_', '.')).Where(t => t.Length >= 4)
            .ToHashSet(StringComparer.OrdinalIgnoreCase);
        int Score(DbObject o) =>
            o == Active ? 100 : explicitNames.Contains(Name(o)) ? 90 :
            explicitNames.Contains(o.Name) ? 80 : previous.Contains(Name(o)) ? 60 :
            previous.Contains(o.Name) ? 50 : o.Name.Split('_').Any(words.Contains) ? 20 : 0;
        var ranked = catalog.Select(o => (Item:o, Rank:Score(o))).OrderByDescending(x => x.Rank).Take(30).ToArray();
        Matches = ranked.Where(x => x.Rank > 0 || catalog.Count <= 30).Select(x => Name(x.Item)).ToArray();
        foreach (var match in ranked.Where(x => x.Rank >= 50).Take(4))
            await Inspect(match.Item, token);
    }

    public async Task<string> Search(string term, CancellationToken token)
    {
        if (term.Length > 128) return "Use a shorter search term.";
        trace("search", term);
        using var cmd = Command(db is SqliteConnection
            ? """
              SELECT 'main.' || o.name FROM main.sqlite_schema o
              WHERE o.type IN ('view','table') AND o.name NOT LIKE 'sqlite_%' AND (
                  instr(lower(o.name),lower(@term))>0 OR EXISTS(
                  SELECT 1 FROM pragma_table_xinfo(o.name,'main') c WHERE instr(lower(c.name),lower(@term))>0))
              ORDER BY o.name LIMIT 40
              """
            : """
              SELECT TOP (40) SCHEMA_NAME(o.schema_id)+N'.'+o.name
              FROM sys.objects o WHERE o.type IN ('U','V') AND o.is_ms_shipped=0 AND
                (CHARINDEX(@term, SCHEMA_NAME(o.schema_id)+N'.'+o.name)>0 OR EXISTS(
                   SELECT 1 FROM sys.columns c WHERE c.object_id=o.object_id AND CHARINDEX(@term,c.name)>0))
              ORDER BY 1
              """, ("@term",term));
        List<string> found = [];
        using var reader = await cmd.ExecuteReaderAsync(token);
        while (await reader.ReadAsync(token)) found.Add(reader.GetString(0));
        Matches = found.ToArray();
        trace("found", string.Join(", ", Matches.Take(6)));
        return JsonSerializer.Serialize(Matches);
    }

    public async Task<string> Describe(string name, CancellationToken token)
    {
        var clean = Normalize(name);
        var candidates = catalog.Where(o => Same(Name(o),clean) || Same(o.Name,clean)).Take(2).ToArray();
        if (candidates.Length != 1) return "Missing or ambiguous object. Search and use schema.name.";
        return await Inspect(candidates[0], token);
    }

    async Task<string> Inspect(DbObject obj, CancellationToken token)
    {
        if (inspected.ContainsKey(obj)) return Name(obj) + " already described.";
        if (inspected.Count >= 16) return "Object inspection limit reached.";
        trace("columns", Name(obj));
        using var cmd = Command(db is SqliteConnection ? SqliteColumns : ServerColumns,
            ("@schema",obj.Schema), ("@name",obj.Name));
        using var reader = await cmd.ExecuteReaderAsync(token);
        var columns = new List<string>();
        while (await reader.ReadAsync(token))
            columns.Add(reader.GetString(0) + " " + reader.GetString(1) + (reader.GetInt32(2) != 0 ? " PK" : ""));
        var keys = new List<string>();
        if (await reader.NextResultAsync(token))
            while (await reader.ReadAsync(token))
                keys.Add(reader.GetString(0));
        if (columns.Count == 0) return "No visible columns.";
        trace("fields", string.Join(", ", columns.Take(12)) + (columns.Count > 12 ? " …" : ""));
        if (keys.Count > 0) trace("keys", string.Join(" · ", keys.Take(4)));
        var text = JsonSerializer.Serialize(new { name = Name(obj), obj.Kind, foreignKeys = keys.Take(32),
            columns = columns.Take(200), incomplete = columns.Count > 200 || keys.Count > 32 });
        inspected[obj] = text;
        return Name(obj) + " inspected.";
    }

    const string ServerColumns = """
        DECLARE @id int=OBJECT_ID(QUOTENAME(@schema)+N'.'+QUOTENAME(@name));
        SELECT c.name, COALESCE(TYPE_NAME(c.user_type_id),N'?'),
          CASE WHEN EXISTS(SELECT 1 FROM sys.index_columns ic JOIN sys.indexes i
            ON i.object_id=ic.object_id AND i.index_id=ic.index_id
            WHERE ic.object_id=@id AND ic.column_id=c.column_id AND i.is_primary_key=1) THEN 1 ELSE 0 END
        FROM sys.columns c WHERE c.object_id=@id AND c.is_hidden=0 ORDER BY c.column_id;
        SELECT TOP (64) CONCAT(f.name, N' #', k.constraint_column_id, N': ',
          OBJECT_SCHEMA_NAME(k.parent_object_id), N'.', OBJECT_NAME(k.parent_object_id), N'.', p.name,
          N' -> ', OBJECT_SCHEMA_NAME(k.referenced_object_id), N'.', OBJECT_NAME(k.referenced_object_id), N'.', r.name)
        FROM sys.foreign_key_columns k JOIN sys.foreign_keys f ON f.object_id=k.constraint_object_id
        JOIN sys.columns p ON p.object_id=k.parent_object_id AND p.column_id=k.parent_column_id
        JOIN sys.columns r ON r.object_id=k.referenced_object_id AND r.column_id=k.referenced_column_id
        WHERE (k.parent_object_id=@id OR k.referenced_object_id=@id) AND f.is_disabled=0
        ORDER BY k.constraint_object_id,k.constraint_column_id;
        """;

    const string SqliteColumns = """
        SELECT name, type, pk FROM pragma_table_xinfo(@name,'main') WHERE hidden<>1 ORDER BY cid;
        SELECT o.name || '#' || k.id || '.' || k.seq || ': main.' || o.name || '.' || k."from" ||
          ' -> main.' || k."table" || '.' || coalesce(k."to",'PRIMARY KEY')
        FROM main.sqlite_schema o JOIN pragma_foreign_key_list(o.name,'main') k
        WHERE o.type='table' AND (o.name=@name OR k."table"=@name)
        ORDER BY o.name,k.id,k.seq LIMIT 64;
        """;
}
