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
sealed class ReadQuery(HashSet<(string Schema, string Name)>? sources) : TSqlFragmentVisitor
{
    readonly HashSet<string> ctes = new(StringComparer.Ordinal);
    bool allowed = true;
    string? refused;

    // Ordinary value functions for an agent read. Everything else is refused,
    // which keeps metadata, security and session functions out by default.
    static readonly HashSet<string> Functions = new(StringComparer.OrdinalIgnoreCase)
    {
        "COUNT", "COUNT_BIG", "SUM", "AVG", "MIN", "MAX", "STDEV", "STDEVP", "VAR", "VARP", "STRING_AGG",
        "APPROX_COUNT_DISTINCT", "CHECKSUM_AGG", "GROUPING", "GROUPING_ID",
        "ROW_NUMBER", "RANK", "DENSE_RANK", "NTILE", "LAG", "LEAD", "FIRST_VALUE", "LAST_VALUE",
        "CUME_DIST", "PERCENT_RANK", "PERCENTILE_CONT", "PERCENTILE_DISC",
        "LEN", "DATALENGTH", "SUBSTRING", "CHARINDEX", "PATINDEX", "REPLACE", "REPLICATE", "REVERSE", "STUFF",
        "LTRIM", "RTRIM", "TRIM", "UPPER", "LOWER", "CONCAT", "CONCAT_WS", "FORMAT", "STR", "SPACE", "QUOTENAME",
        "ASCII", "UNICODE", "CHAR", "NCHAR", "TRANSLATE", "STRING_ESCAPE", "SOUNDEX", "DIFFERENCE", "LEFT", "RIGHT",
        "GETDATE", "GETUTCDATE", "SYSDATETIME", "SYSUTCDATETIME", "SYSDATETIMEOFFSET", "DATEADD", "DATEDIFF",
        "DATEDIFF_BIG", "DATEPART", "DATENAME", "DATEFROMPARTS", "DATETIMEFROMPARTS", "DATETIME2FROMPARTS",
        "SMALLDATETIMEFROMPARTS", "TIMEFROMPARTS", "DATETIMEOFFSETFROMPARTS", "EOMONTH", "YEAR", "MONTH", "DAY",
        "ISDATE", "SWITCHOFFSET", "TODATETIMEOFFSET", "DATETRUNC", "DATE_BUCKET",
        "ABS", "CEILING", "FLOOR", "ROUND", "POWER", "SQRT", "SQUARE", "SIGN", "EXP", "LOG", "LOG10", "PI", "RAND",
        "SIN", "COS", "TAN", "ASIN", "ACOS", "ATAN", "ATN2", "COT", "DEGREES", "RADIANS",
        "ISNULL", "NULLIF", "COALESCE", "IIF", "CHOOSE", "ISNUMERIC", "GREATEST", "LEAST",
        "JSON_VALUE", "JSON_QUERY", "ISJSON", "JSON_PATH_EXISTS", "JSON_OBJECT", "JSON_ARRAY",
        "NEWID", "CHECKSUM", "BINARY_CHECKSUM", "HASHBYTES"
    };

    // Expression nodes an agent read may contain. Any other kind is refused,
    // including calls that ScriptDom gives a node of their own, such as the AI
    // functions, variables, sequences and ODBC calls.
    static readonly HashSet<Type> Expressions =
    [
        typeof(ColumnReferenceExpression), typeof(ScalarSubquery), typeof(ParenthesisExpression),
        typeof(BinaryExpression), typeof(UnaryExpression), typeof(SearchedCaseExpression),
        typeof(SimpleCaseExpression), typeof(CoalesceExpression), typeof(NullIfExpression), typeof(IIfCall),
        typeof(CastCall), typeof(TryCastCall), typeof(ConvertCall), typeof(TryConvertCall),
        typeof(ParseCall), typeof(TryParseCall), typeof(LeftFunctionCall), typeof(RightFunctionCall),
        typeof(AtTimeZoneCall), typeof(FunctionCall), typeof(ParameterlessCall), typeof(JsonKeyValue),
        typeof(IntegerLiteral), typeof(NumericLiteral), typeof(RealLiteral), typeof(MoneyLiteral),
        typeof(StringLiteral), typeof(BinaryLiteral), typeof(NullLiteral), typeof(MaxLiteral),
        typeof(IdentifierLiteral), typeof(OdbcLiteral)
    ];

    public static bool Accepts(string sql, HashSet<(string Schema, string Name)>? sources = null) =>
        Accepts(sql, sources, out _);

    // function names the first refused built-in, so the model can replace it.
    public static bool Accepts(string sql, HashSet<(string Schema, string Name)>? sources, out string? function)
    {
        function = null;
        if (sql.Length is 0 or > 65_536 || sql.Contains('\0')) return false;
        var parser = new TSql170Parser(initialQuotedIdentifiers: true);
        var tree = parser.Parse(new StringReader(sql), out var errors);
        if (errors.Count > 0 || tree is not TSqlScript { Batches: [{ Statements: [SelectStatement { Into: null } select] }] })
            return false;
        return CheckSelect(select, sources, out function);
    }

    // A model sometimes puts independent reads in one request. Only split a
    // batch when every statement parses and passes the same read-only policy.
    public static string[] SeparateReads(string sql, int remaining)
    {
        if (remaining < 2 || sql.Length > 32_768 || sql.Contains('\0') ||
            !sql.AsSpan().TrimEnd().TrimEnd(';').Contains(';')) return [sql];
        var tree = new TSql170Parser(initialQuotedIdentifiers: true).Parse(new StringReader(sql),out var errors);
        if (errors.Count > 0 || tree is not TSqlScript { Batches: [var batch] } ||
            batch.Statements.Count < 2 || batch.Statements.Count > remaining) return [sql];
        var reads = new List<string>();
        foreach (var statement in batch.Statements)
        {
            if (statement is not SelectStatement { Into: null } select || !CheckSelect(select, [])) return [sql];
            reads.Add(sql.Substring(select.StartOffset,select.FragmentLength));
        }
        return reads.ToArray();
    }

    static bool CheckSelect(SelectStatement select, HashSet<(string Schema, string Name)>? sources) =>
        CheckSelect(select, sources, out _);

    static bool CheckSelect(SelectStatement select, HashSet<(string Schema, string Name)>? sources, out string? function)
    {
        var visitor = new ReadQuery(sources);
        // Visit each CTE with only itself and the earlier names in scope,
        // which is how SQL Server binds them. A rejection is never undone.
        if (select.WithCtesAndXmlNamespaces is { } clause)
            foreach (var cte in clause.CommonTableExpressions)
            {
                visitor.ctes.Add(cte.ExpressionName.Value);
                cte.Accept(visitor);
            }
        select.Accept(visitor);
        function = visitor.refused;
        return visitor.allowed;
    }

    public override void Visit(TSqlFragment node)
    {
        if (sources != null)
        {
            // CTE names are local to the one verified SELECT. The visitor still
            // visits each CTE body and checks every physical table it references.
            if (node is NamedTableReference source)
            {
                var name = source.SchemaObject.BaseIdentifier.Value;
                if (source.SchemaObject.SchemaIdentifier is { } owner) sources.Add((owner.Value, name));
                else if (!ctes.Contains(name)) allowed = false;
            }
            if (node is TableReference and not (NamedTableReference or QualifiedJoin or UnqualifiedJoin
                or JoinParenthesisTableReference or QueryDerivedTable or InlineDerivedTable)
                or TableHint or OptimizerHint)
                allowed = false;
            if (node is ScalarExpression && !Expressions.Contains(node.GetType()))
                allowed = false;
            if (node is FunctionCall { CallTarget: null } call && !Functions.Contains(call.FunctionName.Value))
            {
                allowed = false;
                // Report a plain identifier only, never free text from the SQL.
                var called = call.FunctionName.Value;
                if (refused == null && called.Length <= 64 && called.All(c => char.IsAsciiLetterOrDigit(c) || c == '_'))
                    refused = called.ToUpperInvariant();
            }
            if (node is ParameterlessCall { ParameterlessCallType: not ParameterlessCallType.CurrentTimestamp })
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
        HashSet<(string, string)> sources = [];
        if (SeparateReads("SELECT ';' AS s; SELECT 2;",2).Length != 2 ||
            SeparateReads("SELECT 1; DELETE FROM dbo.t;",2).Length != 1 ||
            SeparateReads("SELECT 1; SELECT * INTO dbo.t FROM dbo.s;",2).Length != 1 ||
            SeparateReads("SELECT 1; SELECT 2;",1).Length != 1 ||
            !Accepts(";WITH x AS (SELECT * FROM dbo.t) SELECT * FROM x",sources) ||
            !sources.SetEquals([("dbo","t")]) ||
            Accepts("WITH x AS (SELECT * FROM other.db.t) SELECT * FROM x",[]) ||
            Accepts("WITH x AS (SELECT * FROM dbo.t) DELETE FROM x",[]) ||
            Accepts("WITH x AS (SELECT * FROM dbo.t WITH (XLOCK)) SELECT * FROM x",[]) ||
            Accepts("SELECT * FROM unqualified",[]) ||
            !Accepts("SELECT COUNT_BIG(*) AS total FROM [dbo].[Sample];") ||
            !Accepts("WITH x AS (SELECT 1 n) SELECT n FROM x;") ||
            Accepts("SELECT 1; DELETE FROM dbo.t;") || Accepts("SELECT * INTO dbo.t FROM dbo.s;") ||
            Accepts("SELECT NEXT VALUE FOR dbo.s;") || Accepts("SELECT * FROM other.dbo.t;") ||
            Accepts("SELECT * FROM linked..dbo.t;") || Accepts("SELECT * FROM OPENQUERY(linked, 'SELECT 1')") || Accepts("EXEC dbo.proc;"))
            throw new InvalidDataException("SQL approval check failed.");
        // SQL Server binds an unqualified name to a real object unless a CTE
        // with that name is already declared. A later CTE never makes it local.
        if (Accepts("WITH a AS (SELECT * FROM later), later AS (SELECT 1 AS c) SELECT * FROM a",[]) ||
            Accepts("WITH a AS (SELECT v FROM #t), [#t] AS (SELECT 1 AS c) SELECT v FROM a",[]) ||
            !Accepts("WITH a AS (SELECT 1 AS n), b AS (SELECT n FROM a) SELECT n FROM b",[]) ||
            !Accepts("WITH n AS (SELECT 1 AS i UNION ALL SELECT i + 1 FROM n WHERE i < 3) SELECT i FROM n",[]))
            throw new InvalidDataException("CTE scope check failed.");
        // Metadata and security functions return definitions, principals and
        // secrets without naming a table, so the source list never sees them.
        if (Accepts("SELECT OBJECT_DEFINITION(OBJECT_ID(N'dbo.p')) AS d",[]) ||
            Accepts("SELECT LOGINPROPERTY(N'sa', N'PasswordHash') AS h",[]) ||
            Accepts("SELECT Name, DB_NAME(1) AS n FROM dbo.t",[]) ||
            Accepts("SELECT CURRENT_USER AS u",[]) || Accepts("SELECT {fn USER()} AS u",[]) ||
            Accepts("SELECT Name, DB_NAME(1) AS n FROM dbo.t",[],out var refused) || refused != "DB_NAME" ||
            Accepts("SELECT [x y](1) AS n",[],out refused) || refused != null ||
            !Accepts("SELECT City, COUNT_BIG(*) AS n, MAX(LEN(Name)) AS w, CAST(SUM(Total) AS decimal(18,2)) AS t, " +
                "COALESCE(LEFT(City, 3), N'-') AS c, ROW_NUMBER() OVER (ORDER BY City) AS r, " +
                "DATEADD(day, 1, CURRENT_TIMESTAMP) AS d FROM dbo.t GROUP BY City",[]) ||
            !Accepts("SELECT DB_NAME() AS n;"))
            throw new InvalidDataException("Function scope check failed.");
        // A call with a node of its own never reaches the function list. This
        // one sends each value to an external model and returns its answer.
        if (Accepts("SELECT AI_GENERATE_EMBEDDINGS(Name USE MODEL m) AS e FROM dbo.t",[]) ||
            !Accepts("SELECT JSON_OBJECT('a':1) AS j",[]) ||
            !Accepts("SELECT CAST(Name AS nvarchar(max)) AS c, {d '2020-01-01'} AS d FROM dbo.t",[]))
            throw new InvalidDataException("Expression scope check failed.");
    }
}
