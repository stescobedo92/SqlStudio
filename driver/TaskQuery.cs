using Microsoft.Data.SqlClient;
using Microsoft.Data.Sqlite;
using SQLitePCL;
using static SQLitePCL.raw;

sealed partial class Session
{
    const string ReadFailed = "The read failed while running. Check data types and conversions, then send a different query.";

    // Validation is always local. A rejected command never falls back to the
    // regular script path. Only the manual approval dialog can authorize writes.
    async Task<string?> TaskQuery(AgentSchema schema, string sql, bool run, CancellationToken token,
        Action<string,string>? trace = null, bool share = false)
    {
        const string invalid = "Use one plain read-only SELECT on inspected tables or views in the current database. Describe missing tables first.";
        if (sql.Length is 0 or > 32_768 || sql.Contains('\0')) return invalid;
        if (run && budget <= 0) return "The local result limit was reached. Finish using existing results.";
        HashSet<(string Schema, string Name)> sources = [];
        // Validation never reads rows, so its codes say nothing about values.
        // A failure while reading can depend on them, as in 1/(CASE WHEN ...).
        bool reading = false;
        using var deadline = CancellationTokenSource.CreateLinkedTokenSource(token);
        deadline.CancelAfter(TimeSpan.FromSeconds(90));
        var ct = deadline.Token;
        int before = current.Sets.Count;
        try
        {
            if (db is SqlConnection server)
            {
                if (!ReadQuery.Accepts(sql, sources, out var function))
                    return function == null ? invalid : function + " is not available in agent reads. " +
                        "Use aggregate, string, date, math, conversion or JSON functions on inspected columns.";
                if (!await schema.EnsureSources(sources,ct)) return invalid;
                // SQL Server binds real object and column names without running
                // the statement. Return numeric diagnostics, never server text.
                using var describe = server.CreateCommand();
                describe.CommandTimeout = 25;
                describe.CommandType = System.Data.CommandType.StoredProcedure;
                describe.CommandText = "sys.sp_describe_first_result_set";
                describe.Parameters.Add("@tsql",System.Data.SqlDbType.NVarChar,-1).Value = sql;
                using (var result = await describe.ExecuteReaderAsync(ct))
                    if (!await result.ReadAsync(ct)) return invalid;
                if (run)
                {
                    trace?.Invoke("query",sql);
                    reading = true;
                    await Execute(server, sql, true, ct);
                }
            }
            else if (db is SqliteConnection { Handle: { } handle } sqlite)
            {
                // Let SQLite find the statement boundary, including comments and
                // semicolons inside strings. Do not split SQL using text delimiters.
                bool bound = false;
                strdelegate_authorizer authorize = (_, op, table, column, database, _) =>
                {
                    if (op == SQLITE_READ && database == "main" && table != null)
                    {
                        var item = ("main", table);
                        if (bound) return sources.Contains(item) ? SQLITE_OK : SQLITE_DENY;
                        sources.Add(item);
                        return SQLITE_OK;
                    }
                    return op switch {
                        SQLITE_SELECT or SQLITE_RECURSIVE => SQLITE_OK,
                        SQLITE_FUNCTION when column != null &&
                            !column.Equals("load_extension", StringComparison.OrdinalIgnoreCase) &&
                            !column.Equals("writefile", StringComparison.OrdinalIgnoreCase) &&
                            !column.Equals("readfile", StringComparison.OrdinalIgnoreCase) => SQLITE_OK,
                        _ => SQLITE_DENY
                    };
                };
                void RemoveGuard()
                {
                    if (sqlite3_set_authorizer(handle, (strdelegate_authorizer?)null, null) != SQLITE_OK)
                        sqlite.Close();
                }
                if (sqlite3_set_authorizer(handle, authorize, null) != SQLITE_OK) return invalid;
                try
                {
                    var rc = sqlite3_prepare_v2(handle, sql, out var statement, out string tail);
                    using (statement)
                    {
                        if (rc == SQLITE_AUTH) return invalid;
                        if (rc != SQLITE_OK || statement == null || statement.IsInvalid)
                            return "SQLite could not prepare this read. Check the syntax and column names.";
                        if (sqlite3_stmt_readonly(statement) == 0) return invalid;
                        if (!string.IsNullOrWhiteSpace(tail))
                        {
                            rc = sqlite3_prepare_v2(handle, tail, out var extra);
                            using (extra)
                                if (rc != SQLITE_OK || extra is { IsInvalid: false }) return invalid;
                        }
                    }
                }
                finally { RemoveGuard(); }
                if (!await schema.EnsureSources(sources,ct)) return invalid;
                if (run)
                {
                    bound = true;
                    if (sqlite3_set_authorizer(handle, authorize, null) != SQLITE_OK) return invalid;
                    try
                    {
                        ct.ThrowIfCancellationRequested();
                        trace?.Invoke("query",sql);
                        reading = true;
                        await Execute(sqlite, sql, false, ct);
                    }
                    finally { RemoveGuard(); }
                }
            }
            else return invalid;
            return run && current.Sets.Count == before ? "No rowset returned." : null;
        }
        catch (Exception) when (ct.IsCancellationRequested && !token.IsCancellationRequested)
        {
            return "The read timed out. Try a smaller result or a more selective filter.";
        }
        catch (SqlException ex) when (!ct.IsCancellationRequested)
        {
            if (reading && !share) return ReadFailed;
            var specific = ex.Errors.Cast<SqlError>().FirstOrDefault(e => e.Number is 207 or 208 or 209 or 4104 or 229);
            return Diagnostic(specific?.Number ?? ex.Number);
        }
        catch (SqliteException ex) when (!ct.IsCancellationRequested)
        {
            if (ex.SqliteErrorCode == SQLITE_AUTH) return invalid;
            return reading && !share ? ReadFailed :
                "SQLite " + ex.SqliteErrorCode + ". Check the syntax, table and column names against the schema.";
        }
        finally
        {
            token.ThrowIfCancellationRequested();
        }
    }

    static string Diagnostic(int code) => $"SQL Server {code}. " + (code switch
    {
        207 or 209 or 4104 => "Unknown or ambiguous column or alias. Inspect the exact columns and foreign keys and correct the query.",
        208 => "Object not found. Search and use a visible schema-qualified name.",
        229 => "Permission denied. Stop and explain the missing access.",
        _ => "The query could not be verified or executed. Recheck the schema and syntax."
    });
}
