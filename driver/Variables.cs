using System.Globalization;
using System.Text.RegularExpressions;
using Microsoft.SqlServer.TransactSql.ScriptDom;

// One variable a script uses but never declares, with what the script tells
// about its type. Schema, Table and Column name a column it is compared with,
// for the app to look up in its catalog when the type is still unknown.
record ScriptVariable(string Name, string? Type, string? Hint, string? Schema, string? Table,
    string? Column, List<int> Batches);

// Before an editor run, lists the @variables that each batch uses without
// declaring them, so the app can ask for their values. It only parses: it
// never runs anything and never sees a value.
//
// Ignored: @@globals (a different node), variables declared anywhere in the
// same batch, parameters and variables of procedure, function and trigger
// definitions, table variables, and the parameter names of EXEC p @name = …
static partial class VariableFinder
{
    public static List<ScriptVariable> Find(IReadOnlyList<Batch> batches, out (int Line, string? Message)? error)
    {
        error = null;
        var found = new List<Builder>();
        // Tables the script creates, by name: their columns and types.
        var defined = new Dictionary<string, Dictionary<string, string?>>(StringComparer.OrdinalIgnoreCase);
        for (int index = 0; index < batches.Count; index++)
        {
            var batch = batches[index];
            if (batch.Text.Length > 4 * 1024 * 1024 || batch.Text.Contains('\0'))
            {
                error = (batch.Line, null);
                return [];
            }
            var tree = new TSql170Parser(initialQuotedIdentifiers: true).Parse(new StringReader(batch.Text), out var errors);
            if (errors.Count > 0 || tree is not TSqlScript script)
            {
                error = errors.Count > 0 ? (batch.Line - 1 + errors[0].Line, errors[0].Message) : (batch.Line, null);
                return [];
            }
            script.Accept(new Definitions(defined));
            var scan = new Scan(defined);
            foreach (var statement in script.Batches.SelectMany(b => b.Statements))
            {
                scan.Begin(statement);
                statement.Accept(scan);
            }
            foreach (var use in scan.Uses())
            {
                var builder = found.FirstOrDefault(b => b.Name.Equals(use.Name, StringComparison.OrdinalIgnoreCase));
                if (builder == null)
                {
                    builder = new Builder(use.Name);
                    found.Add(builder);
                }
                if (!builder.Batches.Contains(index)) builder.Batches.Add(index);
                builder.Learn(scan.HintFor(use));
            }
        }
        return found.Select(b => b.Build()).ToList();
    }

    sealed class Builder(string name)
    {
        public string Name { get; } = name;
        public List<int> Batches { get; } = [];
        Hint? first, typed;

        public void Learn(Hint? hint)
        {
            if (hint == null) return;
            first ??= hint;
            if (hint.Type != null) typed ??= hint;
        }

        public ScriptVariable Build()
        {
            var best = typed ?? first;
            return new(Name, best?.Type, best?.Text, best?.Schema, best?.Table, best?.Column, Batches);
        }
    }

    sealed record Hint(string? Type, string Text, string? Schema = null, string? Table = null, string? Column = null);

    sealed class Definitions(Dictionary<string, Dictionary<string, string?>> defined) : TSqlFragmentVisitor
    {
        public override void Visit(CreateTableStatement node)
        {
            if (node.Definition is { } table)
                defined[node.SchemaObjectName.BaseIdentifier.Value] = Columns(table);
        }

        public override void Visit(DeclareTableVariableBody node)
        {
            if (node.Definition is { } table)
                defined[node.VariableName.Value] = Columns(table);
        }

        static Dictionary<string, string?> Columns(TableDefinition table)
        {
            var columns = new Dictionary<string, string?>(StringComparer.OrdinalIgnoreCase);
            foreach (var column in table.ColumnDefinitions)
                columns[column.ColumnIdentifier.Value] = TypeOf(column.DataType);
            return columns;
        }
    }

    // A table reference of the statement being read: its alias or name, and
    // what it names.
    sealed record Source(string? Alias, string? Schema, string Name);

    sealed class Scan(Dictionary<string, Dictionary<string, string?>> defined) : TSqlFragmentVisitor
    {
        readonly List<(int Start, int End)> bodies = [];
        readonly HashSet<string> declared = new(StringComparer.OrdinalIgnoreCase);
        readonly HashSet<VariableReference> skipped = [];
        readonly List<VariableReference> uses = [];
        readonly Dictionary<VariableReference, Hint> hints = [];
        readonly Dictionary<TSqlStatement, List<Source>> sources = [];
        List<Source> current = [];

        public void Begin(TSqlStatement statement)
        {
            current = [];
            sources[statement] = current;
            statement.Accept(new Tables(current));
        }

        bool InBody(TSqlFragment node) =>
            bodies.Any(b => node.StartOffset >= b.Start && node.StartOffset < b.End);

        public IEnumerable<VariableReference> Uses() =>
            uses.Where(u => !skipped.Contains(u) && !InBody(u) && !declared.Contains(u.Name)).OrderBy(u => u.StartOffset);

        public Hint? HintFor(VariableReference use) => hints.GetValueOrDefault(use);

        public override void Visit(ProcedureStatementBodyBase node) =>
            bodies.Add((node.StartOffset, node.StartOffset + node.FragmentLength));

        public override void Visit(TriggerStatementBody node) =>
            bodies.Add((node.StartOffset, node.StartOffset + node.FragmentLength));

        public override void Visit(DeclareVariableElement node)
        {
            if (node is not ProcedureParameter && !InBody(node)) declared.Add(node.VariableName.Value);
        }

        public override void Visit(DeclareTableVariableBody node)
        {
            if (!InBody(node)) declared.Add(node.VariableName.Value);
        }

        public override void Visit(VariableTableReference node) => skipped.Add(node.Variable);

        // EXEC p @name = value: @name names the procedure's parameter.
        public override void Visit(ExecuteParameter node)
        {
            if (node.Variable != null) skipped.Add(node.Variable);
        }

        public override void Visit(VariableReference node) => uses.Add(node);

        void Note(ScalarExpression? expression, Hint? hint)
        {
            if (hint != null && Strip(expression) is VariableReference variable) hints.TryAdd(variable, hint);
        }

        public override void Visit(BooleanComparisonExpression node)
        {
            Note(node.FirstExpression, Operand(node.SecondExpression));
            Note(node.SecondExpression, Operand(node.FirstExpression));
        }

        public override void Visit(BooleanTernaryExpression node)
        {
            var column = Operand(node.FirstExpression);
            Note(node.SecondExpression, column);
            Note(node.ThirdExpression, column);
        }

        public override void Visit(LikePredicate node)
        {
            var column = Operand(node.FirstExpression);
            // A pattern can be longer than the column, so only its kind of text counts.
            var text = column?.Type?.StartsWith("varchar", StringComparison.Ordinal) == true ? "varchar(8000)" : "nvarchar(4000)";
            Note(node.SecondExpression, (column ?? new Hint(null, "LIKE")) with { Type = text });
        }

        public override void Visit(InPredicate node)
        {
            var column = Operand(node.Expression);
            foreach (var value in node.Values) Note(value, column);
        }

        public override void Visit(TopRowFilter node) => Note(node.Expression, new Hint("int", "TOP"));

        public override void Visit(OffsetClause node)
        {
            Note(node.OffsetExpression, new Hint("int", "OFFSET"));
            Note(node.FetchExpression, new Hint("int", "FETCH"));
        }

        public override void Visit(AssignmentSetClause node)
        {
            if (node.Column != null) Note(node.NewValue, Column(node.Column));
        }

        public override void Visit(InsertSpecification node)
        {
            if (node.InsertSource is not ValuesInsertSource { RowValues: var rows } || node.Columns.Count == 0) return;
            foreach (var row in rows)
                for (int i = 0; i < Math.Min(row.ColumnValues.Count, node.Columns.Count); i++)
                    Note(row.ColumnValues[i], Column(node.Columns[i]));
        }

        Hint? Operand(ScalarExpression? expression) => Strip(expression) switch
        {
            ColumnReferenceExpression column => Column(column),
            var other => Literal(other)
        };

        // A column of a table the statement reads or changes. Its type is
        // known when the script creates that table.
        Hint? Column(ColumnReferenceExpression column)
        {
            var parts = column.MultiPartIdentifier?.Identifiers;
            if (parts is not { Count: > 0 }) return null;
            string name = parts[^1].Value;
            string text = string.Join('.', parts.Select(p => p.Value));
            Source? source = parts.Count >= 2
                ? current.FirstOrDefault(s => string.Equals(s.Alias ?? s.Name, parts[^2].Value, StringComparison.OrdinalIgnoreCase))
                    ?? current.FirstOrDefault(s => s.Name.Equals(parts[^2].Value, StringComparison.OrdinalIgnoreCase))
                : current.Count == 1 ? current[0]
                : current.FirstOrDefault(s => defined.TryGetValue(s.Name, out var c) && c.ContainsKey(name));
            if (source == null) return new Hint(null, text, Column: name);
            string? type = defined.TryGetValue(source.Name, out var columns) ? columns.GetValueOrDefault(name) : null;
            return new Hint(type, text, source.Schema, source.Name, name);
        }
    }

    sealed class Tables(List<Source> list) : TSqlFragmentVisitor
    {
        public override void Visit(NamedTableReference node) =>
            list.Add(new(node.Alias?.Value, node.SchemaObject.SchemaIdentifier?.Value, node.SchemaObject.BaseIdentifier.Value));

        public override void Visit(VariableTableReference node) =>
            list.Add(new(node.Alias?.Value, null, node.Variable.Name));
    }

    static ScalarExpression? Strip(ScalarExpression? expression)
    {
        while (expression is ParenthesisExpression p) expression = p.Expression;
        return expression;
    }

    static Hint? Literal(ScalarExpression? expression)
    {
        var e = Strip(expression);
        string sign = "";
        if (e is UnaryExpression { UnaryExpressionType: UnaryExpressionType.Negative or UnaryExpressionType.Positive } unary)
        {
            sign = unary.UnaryExpressionType == UnaryExpressionType.Negative ? "-" : "";
            e = Strip(unary.Expression);
        }
        return e switch
        {
            IntegerLiteral i => new Hint(long.TryParse(i.Value, NumberStyles.None, CultureInfo.InvariantCulture, out var n)
                ? n is >= int.MinValue and <= int.MaxValue ? "int" : "bigint" : "decimal(38,0)", sign + i.Value),
            NumericLiteral d => new Hint(DecimalOf(d.Value), sign + d.Value),
            MoneyLiteral m => new Hint("decimal(19,4)", sign + m.Value),
            StringLiteral s => new Hint(TextOf(s.Value, s.IsNational), (s.IsNational ? "N'" : "'") + Shorten(s.Value) + "'"),
            _ => null
        };
    }

    static string Shorten(string value) => value.Length <= 40 ? value : value[..40];

    static string? DecimalOf(string text)
    {
        if (text.Any(c => c is 'e' or 'E')) return null;
        var dot = text.IndexOf('.');
        // A whole number too large for int: ScriptDom reads it as numeric.
        if (dot < 0) return long.TryParse(text, NumberStyles.None, CultureInfo.InvariantCulture, out _) ? "bigint" : "decimal(38,0)";
        int scale = Math.Clamp(text.Length - dot - 1, 2, 38);
        int precision = Math.Clamp(text[..dot].TrimStart('0').Length + scale, 18, 38);
        return $"decimal({precision},{Math.Min(scale, precision)})";
    }

    [GeneratedRegex(@"\A[0-9]{4}-[0-9]{2}-[0-9]{2}\z", RegexOptions.CultureInvariant)]
    private static partial Regex DateText();

    [GeneratedRegex(@"\A[0-9]{4}-[0-9]{2}-[0-9]{2}[ T][0-9]{2}:[0-9]{2}(:[0-9]{2}(\.[0-9]{1,7})?)?\z", RegexOptions.CultureInvariant)]
    private static partial Regex DateTimeText();

    static string TextOf(string value, bool national) =>
        DateText().IsMatch(value) && QueryParameters.IsDate(value) ? "date"
        : DateTimeText().IsMatch(value) && QueryParameters.IsDateTime(value) ? "datetime2"
        : Guid.TryParseExact(value, "D", out _) || Guid.TryParseExact(value, "B", out _) ? "uniqueidentifier"
        : national ? "nvarchar(4000)" : "varchar(8000)";

    // The parameter type for a column the script declares, when the dialog offers it.
    static string? TypeOf(DataTypeReference? type)
    {
        if (type is not SqlDataTypeReference sql) return null;
        string? Size(int index) => sql.Parameters.Count > index
            ? sql.Parameters[index] is MaxLiteral ? "max" : sql.Parameters[index].Value
            : null;
        return sql.SqlDataTypeOption switch
        {
            SqlDataTypeOption.Int or SqlDataTypeOption.SmallInt or SqlDataTypeOption.TinyInt => "int",
            SqlDataTypeOption.BigInt => "bigint",
            SqlDataTypeOption.Decimal or SqlDataTypeOption.Numeric => $"decimal({Size(0) ?? "18"},{Size(1) ?? "0"})",
            SqlDataTypeOption.Money => "decimal(19,4)",
            SqlDataTypeOption.SmallMoney => "decimal(10,4)",
            SqlDataTypeOption.NVarChar or SqlDataTypeOption.NChar => $"nvarchar({Size(0) ?? "1"})",
            SqlDataTypeOption.VarChar or SqlDataTypeOption.Char => $"varchar({Size(0) ?? "1"})",
            SqlDataTypeOption.Date => "date",
            SqlDataTypeOption.DateTime or SqlDataTypeOption.DateTime2 or SqlDataTypeOption.SmallDateTime => "datetime2",
            SqlDataTypeOption.Bit => "bit",
            SqlDataTypeOption.UniqueIdentifier => "uniqueidentifier",
            _ => null
        };
    }

    // Offline check in the packaged runtime, run by --check-auth.
    public static void Check()
    {
        static List<ScriptVariable> Of(params string[] sql) =>
            Find(sql.Select((text, i) => new Batch(text, 1, i + 1)).ToList(), out _);
        var found = Of(
            "DECLARE @a int = 1; SELECT @a, @@ROWCOUNT, '@s', @b FROM dbo.t WHERE c = @c AND d LIKE @d;",
            "CREATE TABLE #x (Id bigint, Born date); SELECT TOP (@top) Id FROM #x WHERE Born >= @born AND Id = @id;",
            "EXEC dbo.p @name = @value; DECLARE @t TABLE (i int); SELECT i FROM @t;");
        if (!found.Select(v => $"{v.Name}:{v.Type}:{string.Join(',', v.Batches)}")
                .SequenceEqual(["@b::0", "@c::0", "@d:nvarchar(4000):0", "@top:int:1", "@born:date:1", "@id:bigint:1", "@value::2"])
            || Of("SELECT @a +").Count != 0)
            throw new InvalidDataException("Variable detection check failed.");
    }
}
