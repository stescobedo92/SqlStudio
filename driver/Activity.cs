using System.Data;
using System.Globalization;
using System.Text.Json;
using Microsoft.Data.SqlClient;

// The live Activity Monitor. Every query here is fixed, read-only SQL with
// parameters. KILL is the only statement built at run time, and only from a
// whole number the driver parsed and range-checked itself.
sealed class MonitorSession
{
    public int Id { get; set; }
    public string Login { get; set; } = "";
    public string Host { get; set; } = "";
    public string Program { get; set; } = "";
    public string Database { get; set; } = "";
    public string Status { get; set; } = "";
    public string Command { get; set; } = "";
    public string WaitType { get; set; } = "";
    public long WaitMs { get; set; }
    public int BlockedBy { get; set; }
    public long CpuMs { get; set; }
    public long Reads { get; set; }
    public long? ElapsedMs { get; set; }
    public int OpenTransactions { get; set; }
    public bool UserProcess { get; set; }
    public string LoginTime { get; set; } = "";
    public string Sql { get; set; } = "";
}

sealed class MonitorQuery
{
    public long QueryId { get; set; }
    public long Executions { get; set; }
    public double CpuMs { get; set; }
    public double DurationMs { get; set; }
    public double Reads { get; set; }
    public string LastRun { get; set; } = "";
    public string Sql { get; set; } = "";
}

sealed class MonitorSnapshot
{
    public int Spid { get; set; }
    public List<MonitorSession> Sessions { get; } = [];
    public List<MonitorQuery> Top { get; } = [];
    public bool Limited { get; set; }
    public string? Store { get; set; }
}

static class KillTarget
{
    public const int Lowest = 51;
    public const int Highest = 32767;

    // The session must be a JSON number holding a whole number from 51 to
    // 32767. A string, a fraction, an exponent, a boolean or anything else is
    // refused, so KILL never sees text from the request.
    public static bool TryParse(JsonElement? value, out int id)
    {
        id = 0;
        if (value is not { ValueKind: JsonValueKind.Number } number) return false;
        var raw = number.GetRawText();
        if (raw.Any(c => c is '.' or 'e' or 'E' or '+')) return false;
        return number.TryGetInt32(out id) && id is >= Lowest and <= Highest;
    }

    public static string Statement(int id) =>
        id is >= Lowest and <= Highest
            ? "KILL " + id.ToString(CultureInfo.InvariantCulture) + ";"
            : throw new ArgumentOutOfRangeException(nameof(id));

    public static void Check()
    {
        var json = new JsonSerializerOptions(JsonSerializerDefaults.Web);
        static void Ensure(bool ok, string what)
        {
            if (!ok) throw new InvalidDataException("Kill check failed: " + what);
        }
        foreach (var (line, expected) in new (string, int?)[]
        {
            ("""{"op":"kill","session":57}""", 57),
            ("""{"op":"kill","session":51}""", 51),
            ("""{"op":"kill","session":32767}""", 32767),
            ("""{"op":"kill","session":"57"}""", null),
            ("""{"op":"kill","session":"57; SHUTDOWN WITH NOWAIT"}""", null),
            ("""{"op":"kill","session":57.0}""", null),
            ("""{"op":"kill","session":57.5}""", null),
            ("""{"op":"kill","session":5.7e1}""", null),
            ("""{"op":"kill","session":50}""", null),
            ("""{"op":"kill","session":-57}""", null),
            ("""{"op":"kill","session":32768}""", null),
            ("""{"op":"kill","session":99999999999}""", null),
            ("""{"op":"kill","session":true}""", null),
            ("""{"op":"kill","session":null}""", null),
            ("""{"op":"kill","session":[57]}""", null),
            ("""{"op":"kill","session":{"id":57}}""", null),
            ("""{"op":"kill"}""", null),
        })
        {
            var request = JsonSerializer.Deserialize<Request>(line, json)!;
            bool parsed = TryParse(request.Session, out int id);
            Ensure(parsed == expected.HasValue && (!parsed || id == expected), line);
            if (parsed) Ensure(Statement(id) == $"KILL {expected};", "statement " + line);
        }
        foreach (var outside in new[] { 0, 50, -1, 32768, int.MinValue })
        {
            try { Statement(outside); Ensure(false, "statement " + outside); }
            catch (ArgumentOutOfRangeException) { }
        }
    }
}

sealed partial class Session
{
    // The sessions on the server, SQL Studio's own excluded as in the Activity
    // report, with each running request, its wait and blocker, and its text:
    // the batch the client sent, which a sleeping session keeps too, or the
    // running statement of a remote procedure call.
    const string SessionsSql = """
        SELECT TOP (500) s.session_id, s.login_name, s.host_name, s.program_name,
            DB_NAME(COALESCE(r.database_id, s.database_id)) AS database_name,
            COALESCE(r.status, s.status) AS status, r.command, r.wait_type,
            COALESCE(r.wait_time, 0) AS wait_time, COALESCE(r.blocking_session_id, 0) AS blocking_session_id,
            COALESCE(r.cpu_time, s.cpu_time) AS cpu_time, COALESCE(r.logical_reads, s.logical_reads) AS logical_reads,
            r.total_elapsed_time, s.open_transaction_count, s.is_user_process,
            CONVERT(varchar(23), s.login_time, 126) AS login_time,
            LEFT(CASE WHEN b.event_type = N'Language Event' OR t.text IS NULL THEN b.event_info ELSE t.text END, 65536) AS sql_text
        FROM sys.dm_exec_sessions AS s
        LEFT JOIN sys.dm_exec_requests AS r ON r.session_id = s.session_id
        OUTER APPLY sys.dm_exec_sql_text(r.sql_handle) AS t
        OUTER APPLY sys.dm_exec_input_buffer(s.session_id, NULL) AS b
        WHERE s.session_id <> @@SPID
          AND (s.is_user_process = 1 OR r.blocking_session_id > 0
               OR s.session_id IN (SELECT q.blocking_session_id FROM sys.dm_exec_requests AS q WHERE q.blocking_session_id > 0))
        ORDER BY CASE WHEN r.blocking_session_id > 0 THEN 0 ELSE 1 END, COALESCE(r.total_elapsed_time, 0) DESC, s.session_id;
        """;

    // Without sys.dm_exec_input_buffer, for a login that may not read it:
    // sleeping sessions then show no text.
    const string SessionsWithoutConnectionsSql = """
        SELECT TOP (500) s.session_id, s.login_name, s.host_name, s.program_name,
            DB_NAME(COALESCE(r.database_id, s.database_id)) AS database_name,
            COALESCE(r.status, s.status) AS status, r.command, r.wait_type,
            COALESCE(r.wait_time, 0) AS wait_time, COALESCE(r.blocking_session_id, 0) AS blocking_session_id,
            COALESCE(r.cpu_time, s.cpu_time) AS cpu_time, COALESCE(r.logical_reads, s.logical_reads) AS logical_reads,
            r.total_elapsed_time, s.open_transaction_count, s.is_user_process,
            CONVERT(varchar(23), s.login_time, 126) AS login_time, LEFT(t.text, 65536) AS sql_text
        FROM sys.dm_exec_sessions AS s
        LEFT JOIN sys.dm_exec_requests AS r ON r.session_id = s.session_id
        OUTER APPLY sys.dm_exec_sql_text(r.sql_handle) AS t
        WHERE s.session_id <> @@SPID
          AND (s.is_user_process = 1 OR r.blocking_session_id > 0
               OR s.session_id IN (SELECT q.blocking_session_id FROM sys.dm_exec_requests AS q WHERE q.blocking_session_id > 0))
        ORDER BY CASE WHEN r.blocking_session_id > 0 THEN 0 ELSE 1 END, COALESCE(r.total_elapsed_time, 0) DESC, s.session_id;
        """;

    // Query Store totals over the last 24 hours, in the current database.
    const string TopSql = """
        WITH totals AS (
            SELECT p.query_id, SUM(rs.count_executions) AS executions,
                SUM(rs.avg_cpu_time * rs.count_executions) / 1000.0 AS cpu_ms,
                SUM(rs.avg_duration * rs.count_executions) / 1000.0 AS duration_ms,
                SUM(rs.avg_logical_io_reads * rs.count_executions) AS reads,
                MAX(rs.last_execution_time) AS last_run
            FROM sys.query_store_runtime_stats AS rs
            JOIN sys.query_store_plan AS p ON p.plan_id = rs.plan_id
            JOIN sys.query_store_runtime_stats_interval AS i ON i.runtime_stats_interval_id = rs.runtime_stats_interval_id
            WHERE i.end_time >= DATEADD(hour, -24, SYSUTCDATETIME())
            GROUP BY p.query_id)
        SELECT TOP (50) x.query_id, x.executions, x.cpu_ms, x.duration_ms, x.reads,
            CONVERT(varchar(19), x.last_run, 126) AS last_run, LEFT(t.query_sql_text, 65536) AS sql_text
        FROM totals AS x
        JOIN sys.query_store_query AS q ON q.query_id = x.query_id
        JOIN sys.query_store_query_text AS t ON t.query_text_id = q.query_text_id
        ORDER BY CASE @order WHEN 1 THEN x.cpu_ms WHEN 2 THEN x.duration_ms ELSE x.reads END DESC;
        """;

    // Errors that mean a missing permission on a DMV or on Query Store.
    static bool Denied(SqlException e) => e.Number is 229 or 262 or 297 or 300 or 916;

    string Permission => azureDatabase
        ? T("The Activity Monitor needs VIEW DATABASE STATE on this database. Ask its administrator to grant it.",
            "El monitor de actividad necesita VIEW DATABASE STATE en esta base de datos. Pide a su administrador que lo conceda.")
        : T("The Activity Monitor needs VIEW SERVER STATE (VIEW SERVER PERFORMANCE STATE on SQL Server 2022 and later). Ask your administrator to grant it.",
            "El monitor de actividad necesita VIEW SERVER STATE (VIEW SERVER PERFORMANCE STATE en SQL Server 2022 y posteriores). Pide a tu administrador que lo conceda.");

    async Task Monitor(SqlConnection server, Request request, CancellationToken token)
    {
        int order = request.Sort switch
        {
            "cpu" => 1,
            "duration" => 2,
            "reads" => 3,
            _ => throw new InvalidOperationException(T("Unknown sort order.", "Orden desconocido."))
        };
        if (request.View is not ("sessions" or "top"))
            throw new InvalidOperationException(T("Unknown monitor view.", "Vista del monitor desconocida."));
        var snapshot = new MonitorSnapshot();
        using (var who = server.CreateCommand())
        {
            who.CommandTimeout = 10;
            // Without the permission, the DMVs list only this session, so the
            // monitor would look empty instead of failing.
            who.CommandText = """
                SELECT @@SPID, CAST(CASE WHEN CAST(SERVERPROPERTY('EngineEdition') AS int) = 5
                    THEN COALESCE(HAS_PERMS_BY_NAME(DB_NAME(), 'DATABASE', 'VIEW DATABASE STATE'), 0)
                    WHEN COALESCE(HAS_PERMS_BY_NAME(NULL, NULL, 'VIEW SERVER STATE'), 0) = 1 THEN 1
                    WHEN CAST(SERVERPROPERTY('ProductMajorVersion') AS int) >= 16
                    THEN COALESCE(HAS_PERMS_BY_NAME(NULL, NULL, 'VIEW SERVER PERFORMANCE STATE'), 0)
                    ELSE 0 END AS bit)
                """;
            using var reader = await who.ExecuteReaderAsync(token);
            if (await reader.ReadAsync(token))
            {
                snapshot.Spid = Convert.ToInt32(reader.GetValue(0), CultureInfo.InvariantCulture);
                snapshot.Limited = !reader.GetBoolean(1);
            }
        }
        if (snapshot.Limited) Message(Permission);
        if (request.View == "sessions")
        {
            try { await ReadSessions(server, SessionsSql, snapshot, token); }
            catch (SqlException e) when (Denied(e) && !token.IsCancellationRequested)
            {
                snapshot.Sessions.Clear();
                try { await ReadSessions(server, SessionsWithoutConnectionsSql, snapshot, token); }
                catch (SqlException again) when (Denied(again) && !token.IsCancellationRequested)
                {
                    throw new InvalidOperationException(Permission);
                }
            }
        }
        else
        {
            using var state = server.CreateCommand();
            state.CommandTimeout = 10;
            state.CommandText = "SELECT TOP (1) actual_state FROM sys.database_query_store_options;";
            try
            {
                snapshot.Store = Convert.ToInt32(await state.ExecuteScalarAsync(token) ?? 0, CultureInfo.InvariantCulture) switch
                {
                    1 => "read_only",
                    2 => "read_write",
                    3 => "error",
                    _ => "off"
                };
            }
            catch (SqlException e) when (Denied(e) && !token.IsCancellationRequested)
            {
                throw new InvalidOperationException(T("Query Store needs VIEW DATABASE STATE on this database.",
                    "Query Store necesita VIEW DATABASE STATE en esta base de datos."));
            }
            if (snapshot.Store is "read_only" or "read_write")
            {
                using var top = server.CreateCommand();
                top.CommandTimeout = 30;
                top.CommandText = TopSql;
                top.Parameters.Add(new SqlParameter("@order", SqlDbType.Int) { Value = order });
                using var reader = await top.ExecuteReaderAsync(token);
                while (await reader.ReadAsync(token))
                    snapshot.Top.Add(new MonitorQuery
                    {
                        QueryId = reader.GetInt64(0),
                        Executions = reader.IsDBNull(1) ? 0 : reader.GetInt64(1),
                        CpuMs = reader.IsDBNull(2) ? 0 : Convert.ToDouble(reader.GetValue(2), CultureInfo.InvariantCulture),
                        DurationMs = reader.IsDBNull(3) ? 0 : Convert.ToDouble(reader.GetValue(3), CultureInfo.InvariantCulture),
                        Reads = reader.IsDBNull(4) ? 0 : Convert.ToDouble(reader.GetValue(4), CultureInfo.InvariantCulture),
                        LastRun = reader.IsDBNull(5) ? "" : reader.GetString(5),
                        Sql = reader.IsDBNull(6) ? "" : reader.GetString(6),
                    });
            }
        }
        current.Monitor = snapshot;
    }

    static async Task ReadSessions(SqlConnection server, string sql, MonitorSnapshot snapshot, CancellationToken token)
    {
        using var command = server.CreateCommand();
        command.CommandTimeout = 10;
        command.CommandText = sql;
        using var reader = await command.ExecuteReaderAsync(token);
        string Text(int i) => reader.IsDBNull(i) ? "" : reader.GetValue(i).ToString() ?? "";
        long Number(int i) => reader.IsDBNull(i) ? 0 : Convert.ToInt64(reader.GetValue(i), CultureInfo.InvariantCulture);
        while (await reader.ReadAsync(token))
            snapshot.Sessions.Add(new MonitorSession
            {
                Id = (int)Number(0),
                Login = Text(1),
                Host = Text(2),
                Program = Text(3),
                Database = Text(4),
                Status = Text(5),
                Command = Text(6),
                WaitType = Text(7),
                WaitMs = Number(8),
                BlockedBy = (int)Number(9),
                CpuMs = Number(10),
                Reads = Number(11),
                ElapsedMs = reader.IsDBNull(12) ? null : Number(12),
                OpenTransactions = (int)Number(13),
                UserProcess = !reader.IsDBNull(14) && reader.GetBoolean(14),
                LoginTime = Text(15),
                Sql = Text(16),
            });
    }

    // Ends one user session, after the app's confirmation. The driver checks
    // again that it is not this session, that it is a user session and that
    // it is still the session the user confirmed: same login, same login time.
    async Task Kill(SqlConnection server, Request request, CancellationToken token)
    {
        if (!KillTarget.TryParse(request.Session, out int id))
            throw new InvalidOperationException(T($"Choose a session to end: a whole number from {KillTarget.Lowest} to {KillTarget.Highest}.",
                $"Elige una sesión que terminar: un número entero de {KillTarget.Lowest} a {KillTarget.Highest}."));
        using (var check = server.CreateCommand())
        {
            check.CommandTimeout = 10;
            check.CommandText = """
                SELECT @@SPID, s.is_user_process, s.login_name, CONVERT(varchar(23), s.login_time, 126)
                FROM (SELECT 1 AS one) AS x
                LEFT JOIN sys.dm_exec_sessions AS s ON s.session_id = @id;
                """;
            check.Parameters.Add(new SqlParameter("@id", SqlDbType.Int) { Value = id });
            using var reader = await check.ExecuteReaderAsync(token);
            if (!await reader.ReadAsync(token)) throw new InvalidOperationException();
            int spid = Convert.ToInt32(reader.GetValue(0), CultureInfo.InvariantCulture);
            if (spid == id)
                throw new InvalidOperationException(T("SQL Studio does not end its own session.", "SQL Studio no termina su propia sesión."));
            if (reader.IsDBNull(1))
                throw new InvalidOperationException(T($"Session {id} has ended, or this login cannot see it.",
                    $"La sesión {id} terminó o este inicio de sesión no puede verla."));
            if (!reader.GetBoolean(1))
                throw new InvalidOperationException(T($"Session {id} is a system session. SQL Studio only ends user sessions.",
                    $"La sesión {id} es del sistema. SQL Studio solo termina sesiones de usuario."));
            if (reader.GetString(2) != (request.Login ?? "") || reader.GetString(3) != (request.Since ?? ""))
                throw new InvalidOperationException(T($"Session {id} now belongs to another connection. Refresh the monitor and check it again.",
                    $"La sesión {id} pertenece ahora a otra conexión. Actualiza el monitor y vuelve a comprobarla."));
        }
        using var kill = server.CreateCommand();
        kill.CommandTimeout = 30;
        kill.CommandText = KillTarget.Statement(id);
        await kill.ExecuteNonQueryAsync(token);
        Message(T($"Session {id} ended.", $"Sesión {id} terminada."));
    }
}
