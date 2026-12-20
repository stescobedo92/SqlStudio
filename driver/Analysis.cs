using Microsoft.SqlServer.TransactSql.ScriptDom;

// One finding of the T-SQL analysis. Lines and columns are 1-based and count
// from the start of the batch's own text. The app maps them to the editor.
// Deferred: inside a procedure, function or trigger body, which creating the
// module doesn't run.
record Problem(string Rule, int Batch, int Line, int Column, int EndLine, int EndColumn, string? Detail,
               string? Target = null, bool Deferred = false);

// T-SQL analysis while typing and before a run. It parses and never runs
// anything, so it works on a worker without a database connection. Each rule
// reports only what the parse tree proves: a rule that cannot be precise about
// a construct stays silent there.
sealed class Analyzer : TSqlFragmentVisitor
{
    public const int MaxProblems = 500;
    const int MaxText = 4 * 1024 * 1024;

    readonly int batch;
    readonly List<Problem> problems;
    readonly HashSet<string> ctes;
    // DML targets written as an alias of a table in the FROM clause.
    readonly HashSet<TSqlFragment> aliases = new(ReferenceEqualityComparer.Instance);
    // Inside a view, procedure or function, a trigger, or the SELECT of an INSERT.
    int module, trigger, insertSelect, exists;
    // A SET ROWCOUNT with a limit that no DML has followed yet.
    SetRowCountStatement? rowcount;

    Analyzer(int batch, List<Problem> problems, HashSet<string> ctes) =>
        (this.batch, this.problems, this.ctes) = (batch, problems, ctes);

    public static List<Problem> Analyze(IReadOnlyList<Batch> batches)
    {
        var problems = new List<Problem>();
        for (int b = 0; b < batches.Count && problems.Count < MaxProblems; b++)
        {
            var text = batches[b].Text;
            if (text.Length > MaxText || text.Contains('\0'))
            {
                problems.Add(new("SQL000", b, 1, 1, 1, 1, text.Length > MaxText ? "too-large" : "nul"));
                continue;
            }
            var tree = new TSql170Parser(initialQuotedIdentifiers: true).Parse(new StringReader(text), out var errors);
            if (errors.Count > 0 || tree is not TSqlScript script)
            {
                // A syntax error is one problem, at the parser's first error.
                var first = errors.FirstOrDefault();
                int line = Math.Max(first?.Line ?? 1, 1), column = Math.Max(first?.Column ?? 1, 1);
                problems.Add(new("SQL000", b, line, column, line, column + 1, first?.Message));
                continue;
            }
            var names = new CteNames();
            script.Accept(names);
            script.Accept(new Analyzer(b, problems, names.Names));
        }
        return problems;
    }

    sealed class CteNames : TSqlFragmentVisitor
    {
        public readonly HashSet<string> Names = new(StringComparer.OrdinalIgnoreCase);
        public override void Visit(CommonTableExpression node) => Names.Add(node.ExpressionName.Value);
    }

    void Report(string rule, TSqlFragment at, string? detail = null, string? target = null)
    {
        bool deferred = module > 0 || trigger > 0;
        if (problems.Count >= MaxProblems || at.FirstTokenIndex < 0) return;
        var last = at.ScriptTokenStream[Math.Max(at.LastTokenIndex, at.FirstTokenIndex)];
        // A token such as a string can span lines. The range ends after it.
        int endLine = last.Line, endColumn = last.Column + last.Text.Length;
        int breaks = last.Text.Count(c => c == '\n');
        if (breaks > 0)
        {
            endLine += breaks;
            endColumn = last.Text.Length - last.Text.LastIndexOf('\n');
        }
        problems.Add(new(rule, batch, at.StartLine, at.StartColumn, endLine, endColumn, detail, target, deferred));
    }

    static string Text(TSqlFragment fragment, int limit = 80)
    {
        var text = string.Concat(Enumerable.Range(fragment.FirstTokenIndex, fragment.LastTokenIndex - fragment.FirstTokenIndex + 1)
            .Select(i => fragment.ScriptTokenStream[i])
            .Select(t => t.TokenType is TSqlTokenType.WhiteSpace or TSqlTokenType.SingleLineComment or TSqlTokenType.MultilineComment ? " " : t.Text));
        text = string.Join(' ', text.Split(' ', StringSplitOptions.RemoveEmptyEntries));
        return text.Length > limit ? text[..(limit - 1)] + "…" : text;
    }

    static string Quote(string name) => "[" + name.Replace("]", "]]") + "]";

    static string Name(SchemaObjectName name) =>
        string.Join('.', name.Identifiers.Select(i => Quote(i.Value)));

    // ---- SQL001: UPDATE or DELETE without WHERE ----

    public override void ExplicitVisit(UpdateStatement node)
    {
        Unfiltered(node, node.UpdateSpecification, "UPDATE", node.WithCtesAndXmlNamespaces);
        base.ExplicitVisit(node);
    }

    public override void ExplicitVisit(DeleteStatement node)
    {
        Unfiltered(node, node.DeleteSpecification, "DELETE", node.WithCtesAndXmlNamespaces);
        base.ExplicitVisit(node);
    }

    void Unfiltered(TSqlStatement statement, UpdateDeleteSpecificationBase spec, string verb, WithCtesAndXmlNamespaces? with)
    {
        // WHERE CURRENT OF a cursor is a WHERE clause too. TOP limits the rows.
        if (spec?.WhereClause != null || spec?.TopRowFilter != null) return;
        // Table variables, row sets and functions are not tables that keep data.
        if (spec?.Target is not NamedTableReference { SchemaObject: var name } target) return;
        bool single = name.Identifiers.Count == 1;
        // A common table expression filters in its own definition.
        if (single && with?.CommonTableExpressions.Any(c => Same(c.ExpressionName.Value, name.BaseIdentifier.Value)) == true) return;
        // An inner join limits the rows to those that match it.
        if (spec.FromClause != null && spec.FromClause.TableReferences.Any(InnerJoin)) return;
        var table = single ? Aliased(spec.FromClause, name.BaseIdentifier.Value) ?? name : name;
        Report("SQL001", statement, verb, Name(table));
    }

    static bool Same(string a, string b) => string.Equals(a, b, StringComparison.OrdinalIgnoreCase);

    static bool InnerJoin(TableReference reference) => reference switch
    {
        QualifiedJoin { QualifiedJoinType: QualifiedJoinType.Inner } => true,
        JoinTableReference join => InnerJoin(join.FirstTableReference) || InnerJoin(join.SecondTableReference),
        JoinParenthesisTableReference parenthesis => InnerJoin(parenthesis.Join),
        _ => false
    };

    // The table that an alias in FROM stands for.
    static SchemaObjectName? Aliased(FromClause? from, string alias)
    {
        if (from == null) return null;
        foreach (var named in Tables(from.TableReferences))
            if (named.Alias != null && Same(named.Alias.Value, alias)) return named.SchemaObject;
        return null;
    }

    static IEnumerable<NamedTableReference> Tables(IEnumerable<TableReference> references)
    {
        foreach (var reference in references)
        {
            switch (reference)
            {
                case NamedTableReference named:
                    yield return named;
                    break;
                case JoinTableReference join:
                    foreach (var t in Tables([join.FirstTableReference, join.SecondTableReference])) yield return t;
                    break;
                case JoinParenthesisTableReference parenthesis:
                    foreach (var t in Tables([parenthesis.Join])) yield return t;
                    break;
            }
        }
    }

    public override void ExplicitVisit(UpdateSpecification node)
    {
        NoteAlias(node.Target, node.FromClause);
        base.ExplicitVisit(node);
    }

    public override void ExplicitVisit(DeleteSpecification node)
    {
        NoteAlias(node.Target, node.FromClause);
        base.ExplicitVisit(node);
    }

    void NoteAlias(TableReference target, FromClause? from)
    {
        if (target is NamedTableReference { SchemaObject.Identifiers.Count: 1 } named
            && Aliased(from, named.SchemaObject.BaseIdentifier.Value) != null)
            aliases.Add(named);
    }

    // ---- SQL002: = NULL, <> NULL, != NULL ----

    public override void Visit(BooleanComparisonExpression node)
    {
        if (node.ComparisonType is BooleanComparisonType.Equals or BooleanComparisonType.NotEqualToBrackets
            or BooleanComparisonType.NotEqualToExclamation
            && (Null(node.FirstExpression) || Null(node.SecondExpression)))
            Report("SQL002", node, node.ComparisonType == BooleanComparisonType.Equals ? "IS NULL" : "IS NOT NULL");
    }

    static bool Null(ScalarExpression expression) => expression switch
    {
        NullLiteral => true,
        ParenthesisExpression p => Null(p.Expression),
        _ => false
    };

    // ---- SQL003 and SQL007: predicates of WHERE and ON ----

    public override void Visit(WhereClause node)
    {
        if (node.SearchCondition != null) Predicates(node.SearchCondition);
    }

    public override void Visit(QualifiedJoin node)
    {
        if (node.SearchCondition != null) Predicates(node.SearchCondition);
    }

    // Walks the AND, OR and NOT structure of a search condition. A subquery
    // inside it has its own WHERE clause, which the visitor reaches on its own.
    void Predicates(BooleanExpression condition)
    {
        switch (condition)
        {
            case BooleanBinaryExpression both:
                Predicates(both.FirstExpression);
                Predicates(both.SecondExpression);
                break;
            case BooleanParenthesisExpression parenthesis:
                Predicates(parenthesis.Expression);
                break;
            case BooleanNotExpression not:
                Predicates(not.Expression);
                break;
            case BooleanComparisonExpression comparison when comparison.ComparisonType is not
                (BooleanComparisonType.LeftOuterJoin or BooleanComparisonType.RightOuterJoin):
                Sargable(comparison, comparison.FirstExpression, [comparison.SecondExpression]);
                Sargable(comparison, comparison.SecondExpression, [comparison.FirstExpression]);
                break;
            case BooleanTernaryExpression between:
                Sargable(between, between.FirstExpression, [between.SecondExpression, between.ThirdExpression]);
                break;
            case InPredicate { Subquery: null } list:
                Sargable(list, list.Expression, list.Values);
                break;
            case LikePredicate like:
                if (Unwrap(like.FirstExpression) is ColumnReferenceExpression { ColumnType: ColumnType.Regular }
                    && Unwrap(like.SecondExpression) is StringLiteral pattern && pattern.Value.StartsWith('%'))
                    Report("SQL007", like, pattern.Value.Length > 60 ? pattern.Value[..59] + "…" : pattern.Value);
                break;
        }
    }

    static ScalarExpression Unwrap(ScalarExpression expression) =>
        expression is ParenthesisExpression p ? Unwrap(p.Expression) : expression;

    // A function or arithmetic on the column side, and only constants,
    // variables or parameters on the other side: no index seek on the column.
    void Sargable(TSqlFragment predicate, ScalarExpression side, IEnumerable<ScalarExpression> others)
    {
        var wrapped = Unwrap(side);
        if (!Wraps(wrapped) || !Columns(wrapped) || others.Any(o => o == null || !Constant(o))) return;
        Report("SQL003", predicate, Text(wrapped));
    }

    static bool Wraps(ScalarExpression expression) => expression switch
    {
        // CAST(col AS date) keeps a seek on a datetime column.
        CastCall { DataType: SqlDataTypeReference { SqlDataTypeOption: SqlDataTypeOption.Date } } => false,
        ConvertCall { DataType: SqlDataTypeReference { SqlDataTypeOption: SqlDataTypeOption.Date } } => false,
        FunctionCall or CastCall or ConvertCall or TryCastCall or TryConvertCall or CoalesceExpression
            or NullIfExpression or IIfCall or LeftFunctionCall or RightFunctionCall => true,
        BinaryExpression { BinaryExpressionType: BinaryExpressionType.Add or BinaryExpressionType.Subtract
            or BinaryExpressionType.Multiply or BinaryExpressionType.Divide or BinaryExpressionType.Modulo } => true,
        _ => false
    };

    // Whether a column of the row appears in the expression, outside any subquery.
    static bool Columns(TSqlFragment expression)
    {
        var finder = new ColumnFinder();
        expression.Accept(finder);
        return finder.Found && !finder.Subquery;
    }

    // Only literals, variables, parameters and functions of them.
    static bool Constant(ScalarExpression expression)
    {
        var finder = new ColumnFinder();
        expression.Accept(finder);
        return !finder.Found && !finder.Subquery;
    }

    sealed class ColumnFinder : TSqlFragmentVisitor
    {
        public bool Found, Subquery;
        public override void Visit(ColumnReferenceExpression node)
        {
            if (node.ColumnType is ColumnType.Regular or ColumnType.Wildcard) Found = true;
        }
        public override void Visit(ScalarSubquery node) => Subquery = true;
    }

    // ---- SQL004: NOLOCK and READUNCOMMITTED ----

    public override void Visit(TableHint node)
    {
        if (node.HintKind is TableHintKind.NoLock or TableHintKind.ReadUncommitted)
            Report("SQL004", node, node.HintKind == TableHintKind.NoLock ? "NOLOCK" : "READUNCOMMITTED");
    }

    // ---- SQL005: SELECT * in a view, procedure, function or INSERT … SELECT ----

    public override void ExplicitVisit(CreateViewStatement node) => InModule(node, () => base.ExplicitVisit(node));
    public override void ExplicitVisit(AlterViewStatement node) => InModule(node, () => base.ExplicitVisit(node));
    public override void ExplicitVisit(CreateOrAlterViewStatement node) => InModule(node, () => base.ExplicitVisit(node));
    public override void ExplicitVisit(CreateProcedureStatement node) => InModule(node, () => base.ExplicitVisit(node));
    public override void ExplicitVisit(AlterProcedureStatement node) => InModule(node, () => base.ExplicitVisit(node));
    public override void ExplicitVisit(CreateOrAlterProcedureStatement node) => InModule(node, () => base.ExplicitVisit(node));
    public override void ExplicitVisit(CreateFunctionStatement node) => InModule(node, () => base.ExplicitVisit(node));
    public override void ExplicitVisit(AlterFunctionStatement node) => InModule(node, () => base.ExplicitVisit(node));
    public override void ExplicitVisit(CreateOrAlterFunctionStatement node) => InModule(node, () => base.ExplicitVisit(node));

    public override void ExplicitVisit(CreateTriggerStatement node) => InTrigger(() => base.ExplicitVisit(node));
    public override void ExplicitVisit(AlterTriggerStatement node) => InTrigger(() => base.ExplicitVisit(node));
    public override void ExplicitVisit(CreateOrAlterTriggerStatement node) => InTrigger(() => base.ExplicitVisit(node));

    void InTrigger(Action visit)
    {
        trigger++;
        try { visit(); } finally { trigger--; }
    }

    void InModule(TSqlFragment node, Action visit)
    {
        if (node is ViewStatementBody view) Unqualified(view.SchemaObjectName);
        module++;
        try { visit(); } finally { module--; }
    }

    public override void ExplicitVisit(InsertSpecification node)
    {
        bool select = node.InsertSource is SelectInsertSource;
        if (select) insertSelect++;
        try { base.ExplicitVisit(node); } finally { if (select) insertSelect--; }
    }

    public override void ExplicitVisit(ExistsPredicate node)
    {
        // SELECT * in EXISTS only asks whether a row exists.
        exists++;
        try { base.ExplicitVisit(node); } finally { exists--; }
    }

    public override void Visit(SelectStarExpression node)
    {
        if (exists > 0) return;
        if (module > 0) Report("SQL005", node, "module");
        else if (insertSelect > 0) Report("SQL005", node, "insert");
    }

    // ---- SQL006: a table or view without its schema ----

    public override void Visit(NamedTableReference node)
    {
        var name = node.SchemaObject;
        if (name.Identifiers.Count != 1 || aliases.Contains(node)) return;
        var table = name.BaseIdentifier.Value;
        if (table.StartsWith('#') || ctes.Contains(table) || Same(table, "inserted") || Same(table, "deleted")) return;
        Report("SQL006", node, Name(name));
    }

    void Unqualified(SchemaObjectName? name)
    {
        if (name == null || name.SchemaIdentifier != null || name.BaseIdentifier.Value.StartsWith('#')) return;
        Report("SQL006", name, Name(name));
    }

    public override void Visit(CreateTableStatement node) => Unqualified(node.SchemaObjectName);
    public override void Visit(AlterTableStatement node) => Unqualified(node.SchemaObjectName);
    public override void Visit(TruncateTableStatement node) => Unqualified(node.TableName);
    public override void Visit(CreateIndexStatement node) => Unqualified(node.OnName);

    public override void Visit(DropTableStatement node)
    {
        foreach (var name in node.Objects) Unqualified(name);
    }

    public override void Visit(DropViewStatement node)
    {
        foreach (var name in node.Objects) Unqualified(name);
    }

    // ---- SQL008: TEXT, NTEXT, IMAGE and SET ROWCOUNT before DML ----

    public override void Visit(SqlDataTypeReference node)
    {
        var type = node.SqlDataTypeOption switch
        {
            SqlDataTypeOption.Text => "TEXT",
            SqlDataTypeOption.NText => "NTEXT",
            SqlDataTypeOption.Image => "IMAGE",
            _ => null
        };
        if (type != null) Report("SQL008", node, type);
    }

    public override void Visit(SetRowCountStatement node)
    {
        bool off = node.NumberRows is IntegerLiteral { Value: var n } && n.Trim() == "0";
        rowcount = off ? null : node;
    }

    public override void Visit(InsertStatement node) => RowcountBefore();
    public override void Visit(UpdateStatement node) => RowcountBefore();
    public override void Visit(DeleteStatement node) => RowcountBefore();
    public override void Visit(MergeStatement node) => RowcountBefore();

    void RowcountBefore()
    {
        if (rowcount == null) return;
        Report("SQL008", rowcount, "SET ROWCOUNT");
        rowcount = null;
    }

    public static void Check()
    {
        static List<Problem> Run(params string[] sql) => Analyze(sql.Select((text, i) => new Batch(text, 1, i + 1)).ToList());
        static string[] Rules(params string[] sql) => Run(sql).Select(p => p.Rule).ToArray();
        static void Expect(string name, bool ok)
        {
            if (!ok) throw new InvalidDataException("T-SQL analysis check failed: " + name);
        }
        static bool Only(string rule, string sql) => Rules(sql) is var found && found.Length > 0 && found.All(r => r == rule);
        static bool None(string rule, string sql) => !Rules(sql).Contains(rule);

        // SQL001, with the line of the statement inside its batch and the table it changes.
        var unfiltered = Run("SELECT 1;", "SET NOCOUNT ON;\nDELETE FROM dbo.Orders;");
        Expect("SQL001 delete", unfiltered is [{ Rule: "SQL001", Batch: 1, Line: 2, Column: 1, Detail: "DELETE", Target: "[dbo].[Orders]" }]);
        Expect("SQL001 update", Run("update dbo.[a]]b] set x = 1") is [{ Rule: "SQL001", Detail: "UPDATE", Target: "[dbo].[a]]b]" }]);
        Expect("SQL001 alias", Run("UPDATE o SET Status = 1 FROM Sales.Orders AS o") is [{ Rule: "SQL001", Target: "[Sales].[Orders]" }]);
        Expect("SQL001 temp", Rules("DELETE #work") is ["SQL001"]);
        // In a module body the statement runs later, when the module does: it is marked, not run now.
        Expect("SQL001 deferred", Run("CREATE PROCEDURE dbo.p AS DELETE FROM dbo.t") is [{ Rule: "SQL001", Deferred: true }]
            && Run("CREATE TRIGGER dbo.tr ON dbo.t AFTER INSERT AS UPDATE dbo.u SET a = 1") is [{ Rule: "SQL001", Deferred: true }]
            && Run("DELETE FROM dbo.t") is [{ Deferred: false }]);
        foreach (var sql in new[]
        {
            "UPDATE dbo.t SET a = 1 WHERE id = 7", "DELETE dbo.t WHERE CURRENT OF c", "DELETE TOP (100) FROM dbo.t",
            "DELETE FROM @rows", "WITH old AS (SELECT * FROM dbo.t WHERE d < 1) DELETE FROM old",
            "UPDATE o SET a = 1 FROM dbo.t AS o JOIN dbo.u AS u ON u.id = o.id", "TRUNCATE TABLE dbo.t",
            "MERGE dbo.t USING dbo.s ON 1 = 0 WHEN NOT MATCHED THEN INSERT (a) VALUES (1);"
        })
            Expect("SQL001 negative: " + sql, None("SQL001", sql));
        // SQL002
        Expect("SQL002 =", Run("SELECT 1 FROM dbo.t WHERE a = NULL") is [{ Rule: "SQL002", Detail: "IS NULL" }]);
        Expect("SQL002 <>", Run("SELECT 1 FROM dbo.t WHERE NULL <> a") is [{ Rule: "SQL002", Detail: "IS NOT NULL" }]);
        Expect("SQL002 !=", Only("SQL002", "SELECT CASE WHEN a != NULL THEN 1 END FROM dbo.t"));
        foreach (var sql in new[] { "SELECT 1 FROM dbo.t WHERE a IS NULL", "UPDATE dbo.t SET a = NULL WHERE b IS NOT NULL", "SELECT 1 FROM dbo.t WHERE a > NULL" })
            Expect("SQL002 negative: " + sql, None("SQL002", sql));
        // SQL003
        Expect("SQL003 function", Run("SELECT 1 FROM dbo.t WHERE YEAR(t.d) = 2024") is [{ Rule: "SQL003", Detail: "YEAR(t.d)" }]);
        Expect("SQL003 arithmetic", Only("SQL003", "SELECT 1 FROM dbo.t WHERE @n = c + 1"));
        Expect("SQL003 on", Only("SQL003", "SELECT 1 FROM dbo.t JOIN dbo.u ON u.id = t.id AND UPPER(u.code) = 'A'"));
        Expect("SQL003 between", Only("SQL003", "SELECT 1 FROM dbo.t WHERE ISNULL(a, 0) BETWEEN 1 AND 5"));
        Expect("SQL003 in", Only("SQL003", "SELECT 1 FROM dbo.t WHERE LEFT(a, 2) IN ('MX', 'PE')"));
        foreach (var sql in new[]
        {
            "SELECT 1 FROM dbo.t WHERE d >= DATEADD(day, -7, @today)", "SELECT YEAR(d) FROM dbo.t",
            "SELECT 1 FROM dbo.t WHERE CAST(d AS date) = @day", "SELECT 1 FROM dbo.t JOIN dbo.u ON u.id + 1 = t.id",
            "SELECT 1 FROM dbo.t WHERE YEAR(d) = (SELECT MAX(y) FROM dbo.u)", "SELECT 1 FROM dbo.t HAVING SUM(a) > 1",
            "SELECT 1 FROM dbo.t WHERE EXISTS (SELECT 1 FROM dbo.u WHERE u.id = t.id)"
        })
            Expect("SQL003 negative: " + sql, None("SQL003", sql));
        // SQL004
        Expect("SQL004", Run("SELECT a FROM dbo.t WITH (NOLOCK) JOIN dbo.u WITH (READUNCOMMITTED) ON u.id = t.id")
            .Select(p => p.Detail).SequenceEqual(["NOLOCK", "READUNCOMMITTED"]));
        Expect("SQL004 negative", None("SQL004", "SELECT a FROM dbo.t WITH (UPDLOCK, ROWLOCK)"));
        // SQL005
        Expect("SQL005 view", Run("CREATE VIEW dbo.v AS SELECT * FROM dbo.t") is [{ Rule: "SQL005", Detail: "module" }]);
        Expect("SQL005 insert", Run("INSERT INTO dbo.t SELECT * FROM dbo.u") is [{ Rule: "SQL005", Detail: "insert" }]);
        Expect("SQL005 procedure", Only("SQL005", "CREATE PROCEDURE dbo.p AS SELECT t.* FROM dbo.t"));
        foreach (var sql in new[]
        {
            "SELECT * FROM dbo.t", "CREATE VIEW dbo.v AS SELECT a FROM dbo.t WHERE EXISTS (SELECT * FROM dbo.u)",
            "INSERT INTO dbo.t (a) VALUES (1)", "CREATE FUNCTION dbo.f() RETURNS int AS BEGIN RETURN (SELECT COUNT(*) FROM dbo.t) END"
        })
            Expect("SQL005 negative: " + sql, None("SQL005", sql));
        // SQL006
        Expect("SQL006 select", Run("SELECT a FROM Orders") is [{ Rule: "SQL006", Detail: "[Orders]" }]);
        Expect("SQL006 ddl", Rules("CREATE TABLE t (a int); DROP VIEW v; TRUNCATE TABLE w").Count(r => r == "SQL006") == 3);
        Expect("SQL006 update target", Run("UPDATE o SET a = 1 FROM Orders AS o WHERE o.id = 1") is [{ Rule: "SQL006", Detail: "[Orders]" }]);
        foreach (var sql in new[]
        {
            "SELECT a FROM dbo.Orders", "SELECT a FROM #work", "SELECT a FROM @rows",
            "WITH c AS (SELECT 1 AS a) SELECT a FROM c", "CREATE TABLE #t (a int)", "SELECT a FROM sys.objects",
            "CREATE TRIGGER dbo.tr ON dbo.t AFTER INSERT AS SELECT a FROM inserted"
        })
            Expect("SQL006 negative: " + sql, None("SQL006", sql));
        // SQL007
        Expect("SQL007", Run("SELECT 1 FROM dbo.t WHERE name LIKE '%son'") is [{ Rule: "SQL007", Detail: "%son" }]);
        Expect("SQL007 not like", Only("SQL007", "SELECT 1 FROM dbo.t WHERE t.name NOT LIKE N'%a%'"));
        foreach (var sql in new[] { "SELECT 1 FROM dbo.t WHERE name LIKE 'son%'", "SELECT 1 FROM dbo.t WHERE name LIKE @p", "SELECT 1 FROM dbo.t WHERE '%x' LIKE name" })
            Expect("SQL007 negative: " + sql, None("SQL007", sql));
        // SQL008
        Expect("SQL008 types", Run("CREATE TABLE dbo.t (a text, b ntext, c image, d nvarchar(max))").Select(p => p.Detail).SequenceEqual(["TEXT", "NTEXT", "IMAGE"]));
        Expect("SQL008 rowcount", Run("SET ROWCOUNT 10;\nDELETE FROM dbo.t WHERE a = 1;") is [{ Rule: "SQL008", Line: 1, Detail: "SET ROWCOUNT" }]);
        foreach (var sql in new[] { "SET ROWCOUNT 10; SELECT a FROM dbo.t;", "SET ROWCOUNT 10; SET ROWCOUNT 0; DELETE FROM dbo.t WHERE a = 1;", "DECLARE @t varchar(max);" })
            Expect("SQL008 negative: " + sql, None("SQL008", sql));
        // A syntax error is one problem with the parser's line, and the other batches still count.
        var broken = Run("SELECT 1;\nSELEC 2;", "DELETE FROM dbo.t");
        Expect("parse error", broken is [{ Rule: "SQL000", Batch: 0, Line: 2 }, { Rule: "SQL001", Batch: 1 }]);
        Expect("nul", Run("SELECT 1\0") is [{ Rule: "SQL000", Detail: "nul" }]);
        Expect("clean", Run("SELECT a FROM dbo.t WHERE a = @a;", "-- only a comment", "").Count == 0);
        // A long script stops at the limit instead of growing the reply.
        Expect("limit", Run(string.Concat(Enumerable.Repeat("DELETE FROM dbo.t;\n", MaxProblems + 10))).Count == MaxProblems);
    }
}
