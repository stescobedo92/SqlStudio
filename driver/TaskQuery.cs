using Microsoft.Data.SqlClient;
using Microsoft.Data.Sqlite;
using SQLitePCL;
using static SQLitePCL.raw;

sealed partial class Session
{
    // Validation is always local. A rejected command never falls back to the
    // regular script path. Only the manual approval dialog can authorize writes.
    async Task<string?> TaskQuery(AgentSchema schema, string sql, bool run, CancellationToken token, Action<string,string>? trace = null)
    {
        const string invalid = "Use one plain read-only SELECT on inspected tables or views in the current database. Describe missing tables first.";
        if (sql.Length is 0 or > 12000 || sql.Contains('\0')) return invalid;
        using var deadline = CancellationTokenSource.CreateLinkedTokenSource(token);
        deadline.CancelAfter(TimeSpan.FromSeconds(35));
        var ct = deadline.Token;
        int before = current.Sets.Count;
        try
        {
            if (db is SqlConnection server)
            {
                if (!ReadQuery.Accepts(sql, schema)) return invalid;
                // SQL Server binds real object and column names without running
                // the statement. Return numeric diagnostics, never server text.
                using var describe = server.CreateCommand();
                describe.CommandTimeout = 12;
                describe.CommandType = System.Data.CommandType.StoredProcedure;
                describe.CommandText = "sys.sp_describe_first_result_set";
                describe.Parameters.Add("@tsql",System.Data.SqlDbType.NVarChar,-1).Value = sql;
                using (var result = await describe.ExecuteReaderAsync(ct))
                    if (!await result.ReadAsync(ct)) return invalid;
                if (run)
                {
                    trace?.Invoke("query",sql);
                    await Execute(server, sql, true, ct);
                }
            }
            else if (db is SqliteConnection { Handle: { } handle } sqlite)
            {
                var body = sql.Trim().TrimEnd(';').TrimEnd();
                if (body.Contains(';') || !(body.StartsWith("SELECT",StringComparison.OrdinalIgnoreCase)
                    || body.StartsWith("WITH",StringComparison.OrdinalIgnoreCase))) return invalid;
                strdelegate_authorizer authorize = (_, op, table, column, database, view) => op switch
                {
                    SQLITE_SELECT or SQLITE_RECURSIVE => SQLITE_OK,
                    SQLITE_READ when database == "main" && table != null &&
                        (schema.Inspected("main", table) || view != null && schema.Inspected("main",view)) => SQLITE_OK,
                    SQLITE_FUNCTION when column != null && !column.Equals("load_extension", StringComparison.OrdinalIgnoreCase)
                        && !column.Equals("writefile", StringComparison.OrdinalIgnoreCase)
                        && !column.Equals("readfile", StringComparison.OrdinalIgnoreCase) => SQLITE_OK,
                    _ => SQLITE_DENY
                };
                if (sqlite3_set_authorizer(handle, authorize, null) != SQLITE_OK) return invalid;
                try
                {
                    using var cmd = sqlite.CreateCommand();
                    cmd.CommandText = body;
                    cmd.Prepare();
                    ct.ThrowIfCancellationRequested();
                    if (run)
                    {
                        trace?.Invoke("query",sql);
                        await Execute(sqlite, body, false, ct);
                    }
                }
                finally
                {
                    if (sqlite3_set_authorizer(handle, (strdelegate_authorizer?)null, null) != SQLITE_OK)
                        sqlite.Close();
                }
            }
            else return invalid;
            return run && current.Sets.Count == before ? "No rowset returned." : null;
        }
        catch (SqlException ex) when (!ct.IsCancellationRequested)
        {
            var specific = ex.Errors.Cast<SqlError>().FirstOrDefault(e => e.Number is 207 or 208 or 209 or 4104 or 229);
            return Diagnostic(specific?.Number ?? ex.Number);
        }
        catch (SqliteException ex) when (!ct.IsCancellationRequested)
        {
            return ex.SqliteErrorCode == SQLITE_AUTH ? invalid :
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
