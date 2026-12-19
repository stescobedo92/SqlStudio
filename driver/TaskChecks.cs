using Microsoft.Data.Sqlite;

// Executed by --check-auth against the in-memory sample. No client, external
// account or network connection is used for these regression tests.
sealed partial class Session
{
    public static async Task CheckDatabaseTask()
    {
        var events = new List<ChatActivity>();
        using var session = new Session(r => { if (r.Activity != null) events.Add(r.Activity); });
        var request = new Request("connect","demo",null,null,null,null,false,null);
        var ready = await session.Handle(request,CancellationToken.None);
        if (!ready.Connected || session.db is not SqliteConnection) throw new InvalidDataException("Missing demo database.");
        var task = request with {
            Op="task", Database=ready.Database, Agent=true, Action="read", Progress=true, Schema="main", Name="Orders",
            Provider="ollama", Model="offline-model", Messages=[new("user","Show customer names for these orders.")]
        };
        const string join = "SELECT c.Name FROM main.Orders o JOIN main.Customers c ON c.Id = o.CustomerId ORDER BY o.Id DESC LIMIT 2;";
        static string Read(string sql) => System.Text.Json.JsonSerializer.Serialize(new {tool="read",sql});
        async Task<Reply> Run(Request r, params string[] answers)
        {
            session.current = new Reply();
            session.budget = 4_000_000;
            events.Clear();
            int round = 0;
            await session.RunDatabaseTask(r,CancellationToken.None, turn =>
            {
                var context = turn.Context!;
                if (turn.Model != "offline-model" || !context.Contains("CustomerId") ||
                    context.Contains("Ana Torres") != (r.Share && session.current.Sets.Count > 0))
                    throw new InvalidDataException("Invalid task scope, schema or preview.");
                return answers[round++];
            });
            if (round != answers.Length) throw new InvalidDataException("Stopped before completing the task.");
            return session.current;
        }

        async Task Refuse(Request unapproved)
        {
            bool contacted = false;
            try
            {
                await session.RunDatabaseTask(unapproved,CancellationToken.None, _ => { contacted = true; return "Done"; });
            }
            catch (InvalidOperationException) when (!contacted) { return; }
            throw new InvalidDataException("Invalid task permission accepted.");
        }
        await Refuse(task with { Database="different" });
        await Refuse(task with { Write=true });
        await Refuse(task with { Agent=false });
        await Refuse(task with { Agent=false, Action="schema", Share=true });

        var local = await Run(task,
            """{"tool":"search","term":"City"}""",
            """{"tool":"describe","tables":["main.Customers"]}""",
            Read("SELECT badColumn FROM main.Orders;"), Read(join),
            Read("SELECT COUNT(*) AS total FROM main.Orders;"), "Done");
        if (local.Sets.Count != 2 || local.Sets[0].Rows[0][0] != "Ana Torres" || local.Sets[1].Rows[0][0] != "60" ||
            !local.Answer!.Contains(join) || !events.Any(e => e.Phase == "keys") ||
            !events.Any(e => e.Phase == "found" && e.Text!.Contains("Customers")) ||
            !events.Any(e => e.Phase == "retry") || events.Count(e => e.Grid != null) != 2)
            throw new InvalidDataException("Database assistant discovery or retry failed.");
        var shared = await Run(task with {Share=true}, """{"tool":"describe","tables":["main.Customers"]}""",
            Read(join), "Answer based on the approved preview.");
        if (shared.Sets.Count != 1) throw new InvalidDataException("Preview approval failed.");
        var ask = await Run(task with {Agent=false, Action="schema"}, Read(join),
            "```sql\nSELECT unknown FROM main.Orders;\n```", "```sql\nSELECT Id FROM main.Orders;\n```");
        if (ask.Sets.Count != 0 || !ask.Answer!.Contains("SELECT Id")) throw new InvalidDataException("Ask performed a read.");
        var guarded = await Run(task,Read("DELETE FROM main.Orders;"),
            Read("SELECT 1; DROP TABLE main.Orders;"),Read("WITH c AS (SELECT 1) DELETE FROM main.Orders"),
            Read("SELECT COUNT(*) FROM main.Orders"),"Safe.");
        if (guarded.Sets.Count != 1 || guarded.Sets[0].Rows[0][0] != "60")
            throw new InvalidDataException("Task write protection failed.");
        const string cte = "WITH x AS (SELECT ';' AS txt FROM main.Orders LIMIT 1) SELECT txt FROM x; -- literal";
        var recovered = await Run(task, "```sql run\nSELECT 0;\n```\n```sql\nSELECT",
            "Inspecting orders.\n```json\n" + Read(cte) + "\n```", "Done");
        if (recovered.Sets.Count != 1 || recovered.Sets[0].Rows[0][0] != ";" ||
            !events.Any(e => e.Phase == "resume")) throw new InvalidDataException("Partial SQL recovery failed.");
        var multi = await Run(task, "```sql run\nSELECT 1;\n```\n```sql run\nSELECT 2;\n```",
            "[" + Read("SELECT 3") + "," + Read(join) + "]", "Four grids");
        if (multi.Sets.Count != 4 || multi.Sets[3].Rows[0][0] != "Ana Torres")
            throw new InvalidDataException("Independent reads did not complete.");
        var trailing = await Run(task, "Getting the result.\n" + Read("SELECT 42"), "Complete");
        if (trailing.Sets.Count != 1 || trailing.Sets[0].Rows[0][0] != "42")
            throw new InvalidDataException("Final tool request was ignored.");
        var failed = await Run(task, Read(join), "```sql\nSELECT 2", "```sql\nSELECT 3", "```sql\nSELECT 4");
        if (failed.Sets.Count != 1 || !failed.Answer!.Contains(join) || !events.Any(e => e.Phase == "incomplete"))
            throw new InvalidDataException("Lost completed results after interruption.");
        var askOnly = await Run(task with { Agent=false, Action="schema" }, "```sql run\nSELECT 1;\n```");
        if (askOnly.Sets.Count > 0) throw new InvalidDataException("Executed a proposal in Ask mode.");
        var proposal = await Run(task, "```sql\nSELECT 1;\n```","```sql\nSELECT 1;\n```");
        if (proposal.Sets.Count > 0) throw new InvalidDataException("Executed an example.");
        var capped = await Run(task, Enumerable.Range(1,MaxReads).Select(n => Read("SELECT " + n))
            .Append("Finished.").ToArray());
        if (capped.Sets.Count != MaxReads || !events.Any(e => e.Phase == "summary") ||
            !capped.Answer!.Contains("Finished."))
            throw new InvalidDataException("Read limit exceeded.");
        var wide = await Run(task, Read("SELECT Id, CustomerId, Id, Id, Id, Id, Id FROM main.Orders"), "Done");
        var preview = events.Single(e => e.Grid != null).Grid!;
        if (!preview.Truncated || preview.Columns.Length != 6 || preview.Rows.Count != 5 ||
            preview.Rows[0].Length != 6 || wide.Sets[0].Rows.Count != 60)
            throw new InvalidDataException("Live result preview exceeded its limits or replaced the full grid.");
        var limited = await Run(task, Enumerable.Repeat(Read("SELECT Id FROM main.Orders LIMIT 1"), MaxRounds).ToArray());
        if (limited.Sets.Count != 1 || limited.Answer == null) throw new InvalidDataException("Duplicate execution.");

        // Without sharing, a query could still turn a value into an exact row
        // count or a runtime error. Only a coarse band and a fixed message leave.
        async Task<string> Observed(Request r, string sql)
        {
            session.current = new Reply();
            session.budget = 4_000_000;
            events.Clear();
            var contexts = new List<string>();
            await session.RunDatabaseTask(r,CancellationToken.None, turn =>
            {
                contexts.Add(turn.Context!);
                return contexts.Count == 1 ? Read(sql) : "Done";
            });
            return contexts[^1];
        }
        static string Band(string name) => "\"returnedRows\":\"" + name + "\"";
        const string several = "SELECT Id FROM main.Orders LIMIT 37";
        var hidden = await Observed(task,several);
        if (session.current.Sets[0].Rows.Count != 37 || !hidden.Contains(Band("several")) ||
            hidden.Contains("\"returnedRows\":37") || hidden.Contains("previewLimited") ||
            !(await Observed(task with {Share=true},several)).Contains("\"returnedRows\":37") ||
            !(await Observed(task,"SELECT Id FROM main.Orders WHERE 1 = 0")).Contains(Band("none")) ||
            !(await Observed(task,"SELECT COUNT(*) AS total FROM main.Orders")).Contains(Band("one")) ||
            !(await Observed(task,"SELECT a.Id FROM main.Orders a, main.Orders b")).Contains(Band("limit")))
            throw new InvalidDataException("Exact row count left the computer without sharing.");
        const string overflow = "SELECT abs(-9223372036854775807 - 1) AS x";
        await Observed(task,overflow);
        bool generic = events.Any(e => e.Phase == "retry" && e.Text == ReadFailed);
        await Observed(task with {Share=true},overflow);
        if (!generic || !events.Any(e => e.Phase == "retry" && e.Text!.StartsWith("SQLite ")))
            throw new InvalidDataException("Runtime error detail left the computer without sharing.");
    }
}
