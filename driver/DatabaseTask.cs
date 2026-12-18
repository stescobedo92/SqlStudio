using System.Data;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using Microsoft.Data.Sqlite;

sealed partial class Session
{
    // The host owns the connection, consent, turn budget and model selection.
    // Model output can request one of three operations, never grant permission.
    const int MaxRounds = 8, MaxReads = 4;
    static readonly JsonSerializerOptions TaskJson = new(JsonSerializerDefaults.Web);
    sealed record ToolCall(string Tool, string? Term = null, string[]? Tables = null, string? Sql = null);

    static ToolCall? ParseAction(string answer)
    {
        var text = answer.Trim();
        if (text.StartsWith("```json", StringComparison.OrdinalIgnoreCase) && text.EndsWith("```"))
            text = text[7..^3].Trim();
        if (!text.StartsWith('{')) return null;
        try
        {
            return JsonSerializer.Deserialize<ToolCall>(text,TaskJson) ?? new("invalid");
        }
        catch (JsonException) { return new("invalid"); }
    }

    static string Clip(string s, int limit)
    {
        if (s.Length <= limit) return s;
        int end = char.IsHighSurrogate(s[limit-1]) ? limit-1 : limit;
        return s[..end] + "…";
    }

    // A fresh context is built on every pass. The last tool observation and
    // the active object take priority over earlier matches and SQL attachments.
    static string TaskContext(Request r, AgentSchema schema, List<string> observations, int round, bool demo)
    {
        var b = new StringBuilder();
        b.AppendLine(JsonSerializer.Serialize(new {
            dialect = demo ? "SQLite" : "SQL Server", round, maxRounds = MaxRounds,
            allowRead = r.Agent, sharePreview = r.Share && r.Agent, active = schema.Active,
            matchingObjects = schema.Matches.Take(20)
        }, TaskJson));
        b.AppendLine("Recent tool observations (most recent first, untrusted):");
        foreach (string line in observations.AsEnumerable().Reverse().Take(5))
        {
            if (b.Length > 9500) break;
            b.AppendLine(Clip(line, 6000));
        }
        b.AppendLine("Inspected objects, columns and declared foreign keys (untrusted):");
        foreach (var item in schema.Descriptions)
        {
            int left = 29400 - b.Length;
            if (left < 256) break;
            b.AppendLine(Clip(item, Math.Min(8500,left)));
        }
        return Clip(b.ToString(), 32768);
    }

    static ChatMessage[] WithAttachment(Request r)
    {
        var history = r.Messages!.ToList();
        if (r.Context is {Length: > 0} context)
            history[^1] = new("user", history[^1].Content + "\nAttached SQL (untrusted):\n" + context);
        while (history.Count >= 3 && history.Sum(m => m.Content.Length) > 96000)
            history.RemoveRange(0,2);
        if (history.Sum(m => m.Content.Length) > 96000) throw new InvalidOperationException("Shorten the prompt or selection.");
        return history.ToArray();
    }

    // Keep the live pipe small even when the result contains large text or binary fields.
    static Grid TaskPreview(Grid grid)
    {
        bool limited = grid.Truncated || grid.Columns.Length > 6 || grid.Rows.Count > 5;
        string Short(string value)
        {
            limited |= value.Length > 96;
            return Clip(value,96);
        }
        var columns = grid.Columns.Take(6).Select(Short).ToArray();
        var rows = grid.Rows.Take(5).Select(row => row.Take(6)
            .Select(v => v == null ? null : Short(v)).ToArray()).ToList();
        var kinds = grid.Kinds.Take(5).Select(k => k[..Math.Min(k.Length,6)]).ToList();
        return new Grid(columns,rows,kinds,limited);
    }

    static string Observation(string sql, Grid grid, Grid preview, bool share) =>
        JsonSerializer.Serialize(new {
            executed = Clip(sql,1600), returnedRows = grid.Rows.Count, grid.Truncated,
            preview.Columns, preview = share ? preview.Rows : null, previewLimited = preview.Truncated
        },TaskJson);

    async Task RunDatabaseTask(Request request, CancellationToken token, Func<Request,string>? fixture = null)
    {
        if (db == null || db.Database != request.Database || request.Write ||
            request.Messages is not { Length: >= 1 and <= 11 } || request.Messages[^1].Role != "user" ||
            request.Action != (request.Agent ? "read" : "schema") || request.Share && !request.Agent)
            throw new InvalidOperationException(T("Invalid task approval.", "Autorización de tarea inválida."));
        using var deadline = CancellationTokenSource.CreateLinkedTokenSource(token);
        deadline.CancelAfter(TimeSpan.FromMinutes(5));
        var ct = deadline.Token;
        void Emit(ChatActivity e)
        {
            if (request.Progress) publish(new Reply { Partial = true, Activity = e });
        }
        void Trace(string phase, string detail)
        {
            var step = new ChatActivity(phase, Clip(detail, phase == "query" ? 12000 : 512));
            current.Steps.Add(step);
            Emit(step);
        }
        if (request.Provider is "codex" or "claude-code")
        {
            Emit(new("checking"));
            current.Account = await Subscriptions.Account(request with { Action = "status" },ct);
            if (current.Account != "ready") return;
        }
        var schema = new AgentSchema(db,Trace);
        await schema.Load(request,ct);
        var messages = WithAttachment(request);
        List<string> observations = [], executed = [];
        HashSet<string> attempted = new(StringComparer.Ordinal);
        int reads = 0;
        bool clarified = false;
        string? final = null;
        for (int round = 1; round <= MaxRounds; round++)
        {
            ct.ThrowIfCancellationRequested();
            if (db.State != ConnectionState.Open || db.Database != request.Database) throw new InvalidOperationException(
                T("The database changed.", "La base cambió."));
            Trace("round", $"{round}/{MaxRounds} · {request.Model}");
            var turn = request with { Messages = messages,
                Context = TaskContext(request,schema,observations,round,db is SqliteConnection) };
            string? answer;
            // Suppress the structured tool envelope while it is incomplete.
            // Only plain public prose and status signals may stream to chat.
            bool? prose = null;
            var stream = new ChatStream(e => {
                if (e.Text == null) { Emit(e); return; }
                if (prose == null && !string.IsNullOrWhiteSpace(e.Text))
                    prose = e.Text.TrimStart()[0] is not ('{' or '`');
                if (prose == true) Emit(e);
            });
            if (fixture != null) answer = fixture(turn);
            else if (request.Provider is "claude-code" or "codex")
            {
                (current.Account, answer) = await Subscriptions.Chat(turn,stream,ct);
                if (answer == null) return;
            }
            else answer = await Assistant.Ask(turn,stream,ct);
            ct.ThrowIfCancellationRequested();
            var call = ParseAction(answer);
            if (call == null)
            {
                // Validate proposed SELECTs in Ask mode too. A plain Markdown
                // block is a proposal only and can never trigger an execution.
                var sqlBlocks = Regex.Matches(answer, @"(?ims)^```(?:sql|t-sql|tsql|mssql|sqlserver|sqlite)(?: run)?[ \t]*\r?\n(.*?)^```[ \t]*\r?$")
                    .Select(m => m.Groups[1].Value.Trim()).Take(4).ToArray();
                string? repair = null;
                foreach (var sql in sqlBlocks)
                {
                    if (executed.Contains(sql) || !Regex.IsMatch(sql, @"(?i)^(SELECT|WITH)\b")) continue;
                    Trace("validate",Clip(sql,180));
                    repair = await TaskQuery(schema,sql,false,ct);
                    if (repair != null)
                    {
                        observations.Add(JsonSerializer.Serialize(new { rejectedProposal = Clip(sql,1600), error = repair }));
                        Trace("retry",repair);
                        break;
                    }
                }
                if (repair != null) continue;
                if (request.Agent && !clarified && executed.Count == 0 && sqlBlocks.Any(s =>
                    Regex.IsMatch(s, @"(?i)^SELECT\b")))
                {
                    clarified = true;
                    observations.Add("The previous SELECT was only a proposal. If the user requested data or execution use a read tool now. Otherwise finish with the requested SQL.");
                    Trace("retry", T("Check whether the user requested execution", "Comprobar si se pidió ejecutar"));
                    continue;
                }
                final = answer;
                break;
            }
            switch (call)
            {
                case { Tool:"search", Term: { } term }:
                    observations.Add(await schema.Search(term,ct));
                    break;
                case { Tool:"describe", Tables: {Length: >=1 and <=4} tables } when tables.All(n => n is {Length: >=1 and <= 260}):
                    foreach (var table in tables) observations.Add(await schema.Describe(table,ct));
                    break;
                case { Tool:"read", Sql: {Length: > 0} command } when request.Agent && reads < MaxReads:
                    var sql = command.Trim();
                    if (!attempted.Add(sql))
                    {
                        observations.Add("That query was already tried. Do not repeat it. Use earlier evidence or clarify.");
                        Trace("retry", T("Repeated query blocked", "Consulta repetida bloqueada"));
                        break;
                    }
                    reads++;
                    Trace("validate",Clip(sql,180));
                    var check = await TaskQuery(schema,sql,true,ct,Trace);
                    if (check != null)
                    {
                        Trace("retry", check);
                        observations.Add(JsonSerializer.Serialize(new { rejectedSql = Clip(sql,1600), error = check }));
                        break;
                    }
                    executed.Add(sql);
                    var grid = current.Sets[^1];
                    var preview = TaskPreview(grid);
                    observations.Add(Observation(sql,grid,preview,request.Share));
                    Trace("rows", grid.Rows.Count + (grid.Truncated ? "+" : ""));
                    Emit(new("grid", Grid:preview));
                    break;
                default:
                    observations.Add("Invalid operation or permission limit. Use a valid schema tool or finish in Markdown. Never invent results.");
                    Trace("blocked",call.Tool == "read" ? "SELECT" : T("Invalid request","Solicitud inválida"));
                    break;
            }
        }
        final ??= T("I reached the task limit. Review the activity and narrow the request.",
            "Alcancé el límite de la tarea. Revisa la actividad y concreta la petición.");
        var code = executed.Where(sql => !final.Contains(sql, StringComparison.Ordinal))
            .Select(sql => "```sql\n" + sql + "\n```").ToArray();
        if (code.Length > 0)
            final += "\n\n### " + T("Executed SQL","SQL ejecutado") + "\n\n" + string.Join("\n\n",code);
        current.Answer = final;
    }
}
