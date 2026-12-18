using Microsoft.Data.SqlClient;
using Microsoft.Data.Sqlite;
using Microsoft.SqlServer.TransactSql.ScriptDom;
using SQLitePCL;
using static SQLitePCL.raw;

sealed partial class Session
{
    // The approval belongs to one SQL block in the current session. The model
    // has no database credentials and cannot supply the approval flags.
    async Task RunApprovedQuery(Request r, CancellationToken token)
    {
        if (db == null || db.Database != r.Database || r.Batches is not { Length: > 0 })
            throw new InvalidOperationException(T("Check the active database.", "Revisa la base activa."));
        if (r.Provider is "claude-code" or "codex")
        {
            current.Account = await Subscriptions.Account(r with { Action = "status" }, token);
            if (current.Account != "ready")
                throw new InvalidOperationException(T("Sign in to the selected assistant first.",
                    "Inicia sesión en el asistente seleccionado."));
        }
        else if (r.Provider is not ("ollama" or "claude" or "openai"))
            throw new InvalidOperationException("Unknown assistant.");

        token.ThrowIfCancellationRequested();
        var sqlite = (db as SqliteConnection)?.Handle;
        if (!r.Write && (r.Batches is not [{ Count: 1 }] ||
            (db is SqlConnection && !ReadQuery.Accepts(r.Batches[0].Text))))
            throw new InvalidOperationException(T(
                "Read-only mode requires a single SELECT. Review the SQL and explicitly allow changes to run other commands.",
                "Solo lectura requiere un SELECT. Revisa el SQL y autoriza cambios para ejecutar otros comandos."));

        if (sqlite != null)
        {
            strdelegate_authorizer authorize = (_, op, _, name, _, _) => op switch
            {
                SQLITE_READ or SQLITE_SELECT or SQLITE_RECURSIVE => SQLITE_OK,
                SQLITE_FUNCTION => string.Equals(name, "load_extension", StringComparison.OrdinalIgnoreCase)
                    ? SQLITE_DENY : SQLITE_OK,
                SQLITE_ATTACH or SQLITE_DETACH or SQLITE_PRAGMA => SQLITE_DENY,
                _ => r.Write ? SQLITE_OK : SQLITE_DENY
            };
            if (sqlite3_set_authorizer(sqlite, authorize, null) != SQLITE_OK)
                throw new InvalidOperationException("SQLite authorization failed.");
        }
        try
        {
            foreach (var batch in r.Batches)
                for (int i = 0; i < batch.Count; ++i)
                    await Execute(db, batch.Text, r.LimitSimple && r.Batches is [{ Count: 1 }], token);
        }
        catch (SqliteException ex) when (ex.SqliteErrorCode == SQLITE_AUTH)
        {
            throw new InvalidOperationException(T("Operation blocked by the SQLite query permissions.",
                "Los permisos de la consulta SQLite bloquearon la operación."));
        }
        finally
        {
            if (sqlite != null && sqlite3_set_authorizer(sqlite, (strdelegate_authorizer?)null, null) != SQLITE_OK)
                db.Close();
        }
    }
}

// Validate the full parsed batch, including CTEs and nested table sources.
// SQL Server permissions still apply to every read and approved write.
sealed class ReadQuery(AgentSchema? schema) : TSqlFragmentVisitor
{
    bool allowed = true;

    public static bool Accepts(string sql, AgentSchema? schema = null)
    {
        if (sql.Length is 0 or > 65_536 || sql.Contains('\0')) return false;
        var parser = new TSql170Parser(initialQuotedIdentifiers: true);
        var tree = parser.Parse(new StringReader(sql), out var errors);
        if (errors.Count > 0 || tree is not TSqlScript { Batches: [{ Statements: [SelectStatement { Into: null } select] }] })
            return false;
        var visitor = new ReadQuery(schema);
        select.Accept(visitor);
        return visitor.allowed;
    }

    public override void Visit(TSqlFragment node)
    {
        if (schema != null)
        {
            // Autonomous reads must use schema-qualified objects the agent has
            // inspected. Exclude rowset providers, table functions and locking hints.
            if (node is NamedTableReference source &&
                !schema.Inspected(source.SchemaObject.SchemaIdentifier?.Value, source.SchemaObject.BaseIdentifier.Value))
                allowed = false;
            if (node is TableReference and not (NamedTableReference or QualifiedJoin or UnqualifiedJoin
                or JoinParenthesisTableReference or QueryDerivedTable or InlineDerivedTable)
                or TableHint or OptimizerHint or VariableReference or GlobalVariableExpression)
                allowed = false;
        }
        if (node is DataModificationTableReference or SelectSetVariable or NextValueForExpression
            or OpenRowsetTableReference or OpenQueryTableReference or AdHocTableReference
            or BulkOpenRowset or OpenRowsetCosmos or InternalOpenRowset
            or NamedTableReference { SchemaObject.DatabaseIdentifier: not null }
            or NamedTableReference { SchemaObject.ServerIdentifier: not null }
            or FunctionCall { CallTarget: not null })
            allowed = false;
    }

    public static void Check()
    {
        if (!Accepts("SELECT COUNT_BIG(*) AS total FROM [dbo].[Sample];") ||
            !Accepts("WITH x AS (SELECT 1 n) SELECT n FROM x;") ||
            Accepts("SELECT 1; DELETE FROM dbo.t;") || Accepts("SELECT * INTO dbo.t FROM dbo.s;") ||
            Accepts("SELECT NEXT VALUE FOR dbo.s;") || Accepts("SELECT * FROM other.dbo.t;") ||
            Accepts("SELECT * FROM linked..dbo.t;") || Accepts("SELECT * FROM OPENQUERY(linked, 'SELECT 1')") || Accepts("EXEC dbo.proc;"))
            throw new InvalidDataException("SQL approval check failed.");
    }
}
