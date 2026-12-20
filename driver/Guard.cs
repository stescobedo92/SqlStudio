using Microsoft.SqlServer.TransactSql.ScriptDom;

// Decides whether a script for a Production connection runs without asking.
// It protects the user's own SQL and is not a security boundary, so it only
// says read-only when it can prove it. A parse error or any other statement
// makes SQL Studio ask first. It parses and never runs anything.
sealed class ProductionGuard : TSqlFragmentVisitor
{
    bool readOnly = true;

    // ON/OFF options that start transactions or change later writes.
    const SetOptions Unsafe = SetOptions.ImplicitTransactions | SetOptions.RemoteProcTransactions
        | SetOptions.AnsiDefaults | SetOptions.DisableDefCnstChk;

    public static bool ReadOnly(IEnumerable<Batch> batches)
    {
        foreach (var batch in batches)
        {
            if (batch.Text.Length > 4 * 1024 * 1024 || batch.Text.Contains('\0')) return false;
            var tree = new TSql170Parser(initialQuotedIdentifiers: true).Parse(new StringReader(batch.Text), out var errors);
            if (errors.Count > 0 || tree is not TSqlScript script) return false;
            foreach (var statement in script.Batches.SelectMany(b => b.Statements))
                if (!Allowed(statement)) return false;
        }
        return true;
    }

    static bool Allowed(TSqlStatement statement)
    {
        bool kind = statement switch
        {
            SelectStatement { Into: null } => statement.GetType() == typeof(SelectStatement),
            // Variables and table variables live only in this batch.
            DeclareVariableStatement or DeclareTableVariableStatement or SetVariableStatement or PrintStatement => true,
            // Session options that change how results are produced or reported.
            PredicateSetStatement set => (set.Options & Unsafe) == SetOptions.None,
            SetStatisticsStatement or SetTransactionIsolationLevelStatement => true,
            _ => false
        };
        if (!kind) return false;
        var visitor = new ProductionGuard();
        statement.Accept(visitor);
        return visitor.readOnly;
    }

    public override void Visit(TSqlFragment node)
    {
        // Remote and bulk sources, composable DML, sequence increments and
        // linked servers all reach beyond a plain local read.
        if (node is OpenRowsetTableReference or OpenQueryTableReference or AdHocTableReference
            or BulkOpenRowset or OpenRowsetCosmos or InternalOpenRowset or DataModificationTableReference
            or NextValueForExpression or ExecuteStatement or ExecutableEntity
            or SelectStatement { Into: not null }
            or NamedTableReference { SchemaObject.ServerIdentifier: not null })
            readOnly = false;
    }

    public static void Check()
    {
        static bool Reads(params string[] sql) => ReadOnly(sql.Select((text, i) => new Batch(text, 1, i + 1)));
        if (!Reads("SELECT 1;", "WITH c AS (SELECT 1 AS n) SELECT n FROM c") ||
            !Reads("SET NOCOUNT ON; DECLARE @n int = (SELECT COUNT(*) FROM dbo.t); SET @n += 1; PRINT @n;") ||
            !Reads("DECLARE @t TABLE (id int); SELECT id FROM @t; SET STATISTICS IO ON;") ||
            !Reads("SET TRANSACTION ISOLATION LEVEL READ UNCOMMITTED; SELECT * FROM dbo.t WITH (NOLOCK);") ||
            !Reads("-- only a comment") || !Reads())
            throw new InvalidDataException("Production guard read check failed.");
        foreach (var sql in new[]
        {
            "SELECT 1 AS n INTO #t;", "SELECT * FROM OPENROWSET(BULK 'c:\\x', SINGLE_BLOB) AS b;",
            "SELECT * FROM OPENQUERY(linked, 'SELECT 1');", "SELECT * FROM OPENDATASOURCE('a', 'b').db.dbo.t;",
            "SELECT NEXT VALUE FOR dbo.s;", "SELECT * FROM linked.db.dbo.t;", "UPDATE dbo.t SET a = 1;",
            "DELETE FROM dbo.t;", "EXEC dbo.p;", "BEGIN TRAN;", "SET IMPLICIT_TRANSACTIONS ON;", "SET ANSI_DEFAULTS ON;",
            "SET CONTEXT_INFO 0x01;", "TRUNCATE TABLE dbo.t;", "SELECT 1; DROP TABLE dbo.t;", "SELEC 1;",
            "IF 1 = 1 SELECT 1;", "DECLARE c CURSOR FOR SELECT 1;", "USE master;", "WAITFOR DELAY '00:00:01';",
            "INSERT INTO @t SELECT 1;", "MERGE dbo.t USING dbo.s ON 1 = 0 WHEN NOT MATCHED THEN INSERT (a) VALUES (1);"
        })
            if (Reads("SELECT 1;", sql))
                throw new InvalidDataException("Production guard write check failed: " + sql);
    }
}
