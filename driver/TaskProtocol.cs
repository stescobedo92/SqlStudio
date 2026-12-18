using System.Text.Json;
using System.Text.RegularExpressions;

sealed partial class Session
{
    sealed record ToolCall(string Tool, string? Term = null, string[]? Tables = null, string? Sql = null);
    sealed record TaskOutput(ToolCall[] Calls, string[] Proposals, bool Incomplete = false);

    // A JSON action must occupy its own message or one isolated fenced block.
    // Never find commands by extracting arbitrary braces or SQL from prose.
    static ToolCall[]? DecodeTools(string text)
    {
        text = text.Trim();
        if (text.Length == 0 || text[0] is not ('{' or '[')) return null;
        try
        {
            using var json = JsonDocument.Parse(text, new() { MaxDepth = 8 });
            var root = json.RootElement;
            static bool HasTool(JsonElement e) => e.ValueKind == JsonValueKind.Object &&
                e.TryGetProperty("tool",out var tool) && tool.ValueKind == JsonValueKind.String;
            if (HasTool(root)) return [root.Deserialize<ToolCall>(TaskJson)!];
            if (root.ValueKind == JsonValueKind.Array && root.GetArrayLength() is > 0 and <= MaxReads &&
                root.EnumerateArray().All(HasTool))
                return root.Deserialize<ToolCall[]>(TaskJson);
        }
        catch (JsonException) { }
        return text.Contains("\"tool\"",StringComparison.OrdinalIgnoreCase) ? [new("invalid")] : null;
    }

    static bool IsRead(string sql) => Regex.IsMatch(sql, @"^\s*;?\s*(SELECT|WITH)\b",
        RegexOptions.IgnoreCase | RegexOptions.CultureInvariant);

    static TaskOutput ParseTaskOutput(string answer, bool agent)
    {
        var text = answer.Trim();
        if (DecodeTools(text) is { } direct) return new(direct, []);
        var calls = new List<ToolCall>();
        var proposals = new List<string>();
        var blocks = new List<(string Language,string Body)>();
        using var lines = new StringReader(text);
        while (lines.ReadLine() is { } line)
        {
            var header = line.Trim();
            if (header.Length < 3 || header[0] is not ('`' or '~')) continue;
            int count = header.TakeWhile(c => c == header[0]).Count();
            if (count < 3) continue;
            var language = header[count..].Trim().ToLowerInvariant();
            var body = new System.Text.StringBuilder();
            bool closed = false;
            while (lines.ReadLine() is { } next)
            {
                var end = next.Trim();
                if (end.Length >= count && end.All(c => c == header[0])) { closed = true; break; }
                body.AppendLine(next);
            }
            // An incomplete fence invalidates the entire response, including any
            // earlier requests. Retry from scratch, never execute a prefix.
            if (!closed) return new([], [], true);
            blocks.Add((language, body.ToString().Trim()));
        }

        int split = text.LastIndexOf('\n');
        if (blocks.Count == 0 && split >= 0 &&
            DecodeTools(text[(split+1)..]) is { } lastLine)
            return new(lastLine, []);
        if (blocks is [{ Language: "json" or "" } envelope] &&
            DecodeTools(envelope.Body) is { } wrapped)
            return new(wrapped, []);
        foreach (var (language, sql) in blocks)
        {
            if (agent && language == "sql run") calls.Add(new("read",Sql:sql));
            else if (language is "sql" or "sql run" or "tsql" or "t-sql" or "mssql" or "sqlserver" or "sqlite")
                proposals.Add(sql);
        }
        if (calls.Count > MaxReads) return new([new("invalid")], []);
        return new(calls.ToArray(), proposals.ToArray());
    }
}
