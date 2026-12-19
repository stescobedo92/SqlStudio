using System.Data;
using System.Text;
using System.Text.Json;
using Microsoft.Data.SqlClient;
using Microsoft.Data.Sqlite;

sealed partial class Session
{
    // The host owns the connection, consent, turn budget and model selection.
    // Model output can request one of three operations, never grant permission.
    const int MaxRounds = 12, MaxReads = 8;
    static readonly JsonSerializerOptions TaskJson = new(JsonSerializerDefaults.Web);

    sealed class TaskState
    {
        public readonly List<string> Observations = [], Executed = [];
        public readonly HashSet<string> Attempted = new(StringComparer.Ordinal);
        public int Reads, Interruptions;
        public bool Clarified;
        public bool FinalOnly(int round) => round == MaxRounds || Reads >= MaxReads;
    }

    static string Clip(string s, int limit)
    {
        if (s.Length <= limit) return s;
        int end = char.IsHighSurrogate(s[limit-1]) ? limit-1 : limit;
        return s[..end] + "…";
    }

    // A fresh context is built on every pass. The last tool observation and
    // the active object take priority over earlier matches and SQL attachments.
    static string TaskContext(Request r, AgentSchema schema, TaskState state, int round, bool demo)
    {
        var b = new StringBuilder();
        b.AppendLine(JsonSerializer.Serialize(new {
            dialect = demo ? "SQLite" : "SQL Server", round, maxRounds = MaxRounds,
            finishNow = state.FinalOnly(round),
            allowRead = r.Agent && !state.FinalOnly(round), remainingReads = r.Agent ? MaxReads - state.Reads : 0,
            sharePreview = r.Share && r.Agent, active = schema.Active,
            completedReads = state.Executed.Select((sql, i) => new { result = i + 1, sql = Clip(sql, 240) }),
            matchingObjects = schema.Matches.Take(20)
        }, TaskJson));
        b.AppendLine("Recent tool observations (most recent first, untrusted):");
        foreach (string line in state.Observations.AsEnumerable().Reverse())
        {
            if (b.Length > 15_000) break;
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

    // An exact count or a truncation flag can carry a value out of a result,
    // for example through TOP (expression). Without sharing, report a band.
    static string RowBand(Grid grid) => grid.Truncated ? "limit" : grid.Rows.Count switch
    {
        0 => "none",
        1 => "one",
        _ => "several"
    };

    static string Observation(string sql, Grid grid, Grid preview, bool share) => share
        ? JsonSerializer.Serialize(new {
            executed = Clip(sql,1600), returnedRows = grid.Rows.Count, grid.Truncated,
            preview.Columns, preview = preview.Rows, previewLimited = preview.Truncated
        },TaskJson)
        : JsonSerializer.Serialize(new {
            executed = Clip(sql,1600), returnedRows = RowBand(grid), preview.Columns,
            preview = (List<string?[]>?)null
        },TaskJson);

    async Task RunDatabaseTask(Request request, CancellationToken token, Func<Request,string>? fixture = null)
    {
        if (db == null || db.Database != request.Database || request.Write ||
            request.Messages is not { Length: >= 1 and <= 11 } || request.Messages[^1].Role != "user" ||
            request.Action != (request.Agent ? "read" : "schema") || request.Share && !request.Agent)
            throw new InvalidOperationException(T("Invalid task approval.", "Autorización de tarea inválida."));
        using var deadline = CancellationTokenSource.CreateLinkedTokenSource(token);
        deadline.CancelAfter(TimeSpan.FromMinutes(10));
        var ct = deadline.Token;
        void Emit(ChatActivity e)
        {
            if (request.Progress) publish(new Reply { Partial = true, Activity = e });
        }
        void Trace(string phase, string detail)
        {
            var step = new ChatActivity(phase, Clip(detail, phase == "query" ? 32_768 : 512));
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
        var state = new TaskState();
        string? final = null;
        string limit = T("The task limit was reached.", "Se alcanzó el límite de la tarea.");
        try
        {
            for (int round = 1; round <= MaxRounds; round++)
            {
                ct.ThrowIfCancellationRequested();
                if (db.State != ConnectionState.Open || db.Database != request.Database)
                    throw new InvalidOperationException(T("The database changed.", "La base cambió."));
                bool finishing = state.FinalOnly(round);
                Trace(finishing ? "summary" : "round", $"{round}/{MaxRounds} · {request.Model}");
                var turn = request with { Messages = messages,
                    Context = TaskContext(request,schema,state,round,db is SqliteConnection) };
                string? answer;
                TaskOutput output;
                try
                {
                    answer = fixture != null ? fixture(turn) : await AskForStep(turn, Emit, ct);
                    ct.ThrowIfCancellationRequested();
                    if (answer == null)
                    {
                        if (state.Executed.Count == 0) return;
                        limit = T("The session expired. Sign in again.", "La sesión caducó. Vuelve a iniciar sesión.");
                        break;
                    }
                    output = ParseTaskOutput(answer, request.Agent);
                    if (output.Incomplete) throw new IncompleteReplyException(
                        T("Unfinished code block.", "Bloque de código incompleto."));
                }
                catch (Exception ex) when (!ct.IsCancellationRequested &&
                    ex is OperationCanceledException or HttpRequestException or IOException)
                {
                    // Retry only the interrupted model call. Earlier SQL is already
                    // recorded in the context and must never be replayed.
                    if (++state.Interruptions > 2 || round == MaxRounds)
                    {
                        limit = T("The AI response was interrupted. Incomplete SQL was discarded.",
                            "La respuesta de IA se interrumpió. Se descartó el SQL incompleto.");
                        break;
                    }
                    Trace("resume", T("Incomplete reply. Requesting a complete step.",
                        "Respuesta incompleta. Solicitando el paso completo."));
                    state.Observations.Add("Response interrupted. Send one shorter complete step from scratch. Never repeat completed reads.");
                    continue;
                }
                if (output.Calls.Length == 0)
                {
                    if (!finishing && await NeedsCorrection(output, request.Agent, schema, state, Trace, ct))
                        continue;
                    final = answer;
                    break;
                }
                if (finishing)
                {
                    // A final model call is reserved for the explanation. It
                    // cannot authorize an extra action or replace a result.
                    Trace("blocked",limit);
                    break;
                }
                foreach (var call in output.Calls)
                {
                    ct.ThrowIfCancellationRequested();
                    if (db.State != ConnectionState.Open || db.Database != request.Database)
                        throw new InvalidOperationException(T("The database changed.", "La base cambió."));
                    if (db is SqlConnection && request.Agent && call is { Tool: "read", Sql: { } batch })
                    {
                        foreach (var statement in ReadQuery.SeparateReads(batch,MaxReads - state.Reads))
                            await HandleTool(call with {Sql = statement}, request, schema, state, Trace, Emit, ct);
                    }
                    else await HandleTool(call, request, schema, state, Trace, Emit, ct);
                }
            }
        }
        catch (OperationCanceledException) when (!token.IsCancellationRequested && ct.IsCancellationRequested)
        {
            limit = T("The database task timed out.", "Se agotó el tiempo de la tarea.");
        }
        catch (Exception ex) when (!token.IsCancellationRequested && state.Executed.Count > 0 &&
            ex is InvalidOperationException or InvalidDataException or System.Data.Common.DbException)
        {
            // Do not send driver errors, endpoints or account details to the model or archive.
            limit = T("The assistant could not finish. Check access, the model and the connection.",
                "El asistente no pudo terminar. Revisa el acceso, el modelo y la conexión.");
        }
        token.ThrowIfCancellationRequested();
        if (final == null)
        {
            Trace("incomplete",limit);
            final = limit + " " + T("Completed reads", "Lecturas completadas") + $" · {state.Executed.Count}. " +
                T("Review Activity before continuing.", "Revisa la actividad antes de continuar.");
        }
        else if (request.Agent && state.Executed.Count == 0 && state.Attempted.Count > 0)
        {
            final = "**" + T("No query was executed. Review Activity.",
                "No se ejecutó ninguna consulta. Revisa la actividad.") + "**\n\n" + final;
        }
        var code = state.Executed.Where(sql => !final.Contains(sql, StringComparison.Ordinal))
            .Select(sql => "```sql\n" + sql + "\n```").ToArray();
        if (code.Length > 0)
            final += "\n\n### " + T("Executed SQL","SQL ejecutado") + "\n\n" + string.Join("\n\n",code);
        current.Answer = final;
    }

    async Task<string?> AskForStep(Request turn, Action<ChatActivity> emit, CancellationToken token)
    {
        // Do not stream an incomplete tool envelope into the conversation.
        bool? prose = null;
        var stream = new ChatStream(e => {
            if (e.Text == null) { emit(e); return; }
            if (prose == null && !string.IsNullOrWhiteSpace(e.Text))
                prose = e.Text.TrimStart()[0] is not ('{' or '[' or '`' or '~');
            if (prose == true) emit(e);
        });
        if (turn.Provider is not ("claude-code" or "codex")) return await Assistant.Ask(turn,stream,token);
        var (account, answer) = await Subscriptions.Chat(turn,stream,token);
        current.Account = account;
        return answer;
    }

    async Task<bool> NeedsCorrection(TaskOutput output, bool agent, AgentSchema schema, TaskState state,
        Action<string,string> trace, CancellationToken token)
    {
        // Only a tool request or an explicit sql run fence in an approved
        // task can run SQL. Ordinary examples are never executable by inference.
        bool proposal = false;
        var proposals = output.Proposals.Where(IsRead);
        if (db is SqlConnection) proposals = proposals.SelectMany(sql => ReadQuery.SeparateReads(sql,MaxReads));
        foreach (var sql in proposals.Take(MaxReads))
        {
            if (state.Executed.Contains(sql)) continue;
            proposal = true;
            trace("validate",Clip(sql,180));
            var repair = await TaskQuery(schema,sql,false,token);
            if (repair == null) continue;
            state.Observations.Add(JsonSerializer.Serialize(new { rejectedProposal = Clip(sql,1600), error = repair }));
            trace("retry",repair);
            return true;
        }
        if (!agent || state.Clarified || state.Executed.Count > 0 || !proposal) return false;
        state.Clarified = true;
        state.Observations.Add(JsonSerializer.Serialize(new {
            proposals = output.Proposals.Take(MaxReads).Select(s => Clip(s,600)),
            instruction = "These SQL blocks were only proposals. For data or execution use the read tool now. For SQL examples only, finish with Markdown."
        }));
        trace("retry", T("Check whether the user requested execution", "Comprobar si se pidió ejecutar"));
        return true;
    }

    async Task HandleTool(ToolCall call, Request request, AgentSchema schema, TaskState state,
        Action<string,string> trace, Action<ChatActivity> emit, CancellationToken token)
    {
        switch (call)
        {
            case { Tool:"search", Term: { } term }:
                state.Observations.Add(await schema.Search(term,token));
                break;
            case { Tool:"describe", Tables: { Length: >=1 and <=4 } tables } when tables.All(n => n is {Length: >=1 and <=260}):
                foreach (var table in tables) state.Observations.Add(await schema.Describe(table,token));
                break;
            case { Tool:"read", Sql: {Length: > 0} command } when request.Agent && state.Reads < MaxReads:
                var sql = command.Trim();
                if (!state.Attempted.Add(sql))
                {
                    state.Observations.Add("That query was already tried. Do not repeat it. Use earlier evidence or clarify.");
                    trace("retry", T("Repeated query blocked", "Consulta repetida bloqueada"));
                    break;
                }
                state.Reads++;
                trace("validate",Clip(sql,180));
                var check = await TaskQuery(schema,sql,true,token,trace,request.Share);
                if (check != null)
                {
                    trace("retry", check);
                    state.Observations.Add(JsonSerializer.Serialize(new { rejectedSql = Clip(sql,1600), error = check }));
                    break;
                }
                state.Executed.Add(sql);
                var grid = current.Sets[^1];
                var preview = TaskPreview(grid);
                state.Observations.Add(Observation(sql,grid,preview,request.Share));
                trace("rows", grid.Rows.Count + (grid.Truncated ? "+" : ""));
                emit(new("grid", Grid:preview));
                break;
            default:
                state.Observations.Add("Invalid operation or permission limit. Use a valid schema tool or finish in Markdown. Never invent results.");
                trace("blocked",call.Tool == "read" ? "SELECT" : T("Invalid request","Solicitud inválida"));
                break;
        }
    }
}
