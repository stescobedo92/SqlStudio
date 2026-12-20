using System.Data;
using System.Data.Common;
using System.Globalization;
using System.Text;
using System.Text.Json;
using System.Xml;
using Microsoft.Data.SqlClient;
using Microsoft.SqlServer.TransactSql.ScriptDom;

// Execution plans. The estimated plan parses every batch first and refuses any
// script that could turn SHOWPLAN off, so nothing in it can run. The XML from
// the server becomes a compact tree here, with a reader that refuses DTDs.
sealed partial class Session
{
    const string ShowplanColumn = "Microsoft SQL Server 2005 XML Showplan";
    const int MaxPlansChars = 32 * 1024 * 1024;
    const int MaxPlans = 256;
    // Set only while an editor run asked for its actual plan.
    bool capturePlans;
    int planBudget;
    // The limits, as fields so the offline check can use small ones.
    int planLimit = PlanReader.MaxChars;
    int planCount = MaxPlans;

    static bool IsShowplan(DbDataReader reader) =>
        reader.FieldCount == 1 && reader.GetName(0) == ShowplanColumn
        && reader.GetDataTypeName(0) is "xml" or "nvarchar" or "ntext";

    // Moves plan rows out of the results. A plan over the limits keeps only a
    // marker, and the reader skips the rest of its value.
    void ReadPlans(DbDataReader reader, bool actual, CancellationToken token)
    {
        var buffer = new char[64 * 1024];
        while (reader.Read())
        {
            token.ThrowIfCancellationRequested();
            if (reader.IsDBNull(0)) continue;
            if (current.Plans.Count >= planCount)
            {
                if (!current.Messages.Contains(PlanLimit)) Message(PlanLimit);
                continue;
            }
            int limit = Math.Min(planLimit, planBudget);
            var text = new StringBuilder();
            for (long at = 0; text.Length <= limit;)
            {
                long read = reader.GetChars(0, at, buffer, 0, buffer.Length);
                if (read <= 0) break;
                text.Append(buffer, 0, (int)read);
                at += read;
            }
            if (text.Length > limit)
            {
                current.Plans.Add(new Plan { Actual = actual, TooLarge = true });
                continue;
            }
            planBudget -= text.Length;
            current.Plans.Add(PlanReader.Parse(text.ToString(), actual));
        }
    }

    string PlanLimit => T($"Only the first {planCount} plans are shown.", $"Solo se muestran los primeros {planCount} planes.");

    // Offline: a plan over its own limit, or over what is left of the total,
    // keeps only a marker, and plans beyond the count limit are dropped.
    public static void CheckPlanLimits()
    {
        using var session = new Session(_ => { });
        session.planLimit = 100;
        session.planBudget = 250;
        session.planCount = 5;
        var table = new DataTable();
        table.Columns.Add(ShowplanColumn, typeof(char[]));
        string Document(int size) => "<ShowPlanXML>" + new string(' ', size - 27) + "</ShowPlanXML>";
        foreach (var size in new[] { 50, 150, 80, 90, 60, 40, 40 }) table.Rows.Add(Document(size).ToCharArray());
        using var reader = table.CreateDataReader();
        session.ReadPlans(reader, true, CancellationToken.None);
        var plans = session.current.Plans;
        if (plans.Select(p => p.TooLarge).SequenceEqual([false, true, false, false, true]) is false ||
            plans.Any(p => p.TooLarge ? p.Xml != null : p.Xml?.Length is not (50 or 80 or 90) || p.Error != null) ||
            session.planBudget != 30 || session.current.Messages.Count != 1)
            throw new InvalidDataException("Plan size limits check failed.");
    }

    // Fixed SET statements only. They never contain user text.
    static async Task SetOption(DbConnection server, string sql, CancellationToken token)
    {
        using var command = server.CreateCommand();
        command.CommandTimeout = 15;
        command.CommandText = sql;
        await command.ExecuteNonQueryAsync(token);
    }

    // Turns session options back off after errors and cancellation too.
    static async Task<bool> Restore(DbConnection server, IEnumerable<string> statements)
    {
        foreach (var sql in statements)
        {
            try
            {
                if (server.State != ConnectionState.Open) return false;
                using var command = server.CreateCommand();
                command.CommandTimeout = 5;
                command.CommandText = sql;
                await command.ExecuteNonQueryAsync(CancellationToken.None);
            }
            catch (Exception) { return false; }
        }
        return true;
    }

    // A session that cannot turn a plan option off is closed instead of being
    // left in that mode. The app sees Connected = false and drops it.
    void EndSession(string option)
    {
        db?.Dispose();
        db = null;
        var note = T($"SQL Studio could not turn {option} off, so it closed the session. Reconnect to continue.",
            $"SQL Studio no pudo desactivar {option} y cerró la sesión. Vuelve a conectar para continuar.");
        Message(note);
        current.Error ??= note;
    }

    // What an editor run adds around its batches, with the statement that undoes it.
    static (string On, string Off)[] Capture(DbConnection connection, Request request) =>
        connection is not SqlConnection ? [] :
        [
            .. request.ActualPlan ? new[] { ("SET STATISTICS XML ON;", "SET STATISTICS XML OFF;") } : [],
            .. request.Statistics ? new[] { ("SET STATISTICS IO, TIME ON;", "SET STATISTICS IO, TIME OFF;") } : [],
        ];

    // The estimated plan: refused before the session is touched unless every
    // batch parses and none changes a plan option. Each batch runs once under
    // SHOWPLAN_XML, which compiles it and returns its plan without executing it.
    async Task EstimatedPlan(SqlConnection server, Batch[] batches, Action<Batch> running, CancellationToken token)
    {
        var refused = await OnLargeStack(() => ShowplanCheck.Refusal(batches));
        if (refused != null)
        {
            Refuse(refused);
            return;
        }
        planBudget = MaxPlansChars;
        try
        {
            await SetOption(server, "SET SHOWPLAN_XML ON;", token);
            foreach (var batch in batches)
            {
                running(batch);
                token.ThrowIfCancellationRequested();
                using var command = server.CreateCommand();
                command.CommandTimeout = 60;
                command.CommandText = batch.Text;
                using var reader = await command.ExecuteReaderAsync(CommandBehavior.SequentialAccess, token);
                using var cancellation = token.Register(command.Cancel);
                do
                {
                    if (reader.FieldCount == 0) continue;
                    // Under SHOWPLAN a batch only returns plans. Anything else stops here.
                    if (!IsShowplan(reader))
                        throw new InvalidOperationException(T("The server returned rows instead of a plan. SQL Studio stopped.",
                            "El servidor devolvió filas en lugar de un plan. SQL Studio se detuvo."));
                    ReadPlans(reader, false, token);
                } while (await reader.NextResultAsync(token));
            }
        }
        finally
        {
            // @@TRANCOUNT is read only once SHOWPLAN is off: before, it would return a plan.
            if (await Restore(server, ["SET SHOWPLAN_XML OFF;"])) current.Transactions = await OpenTransactions();
            else EndSession("SHOWPLAN_XML");
        }
    }

    void Refuse(PlanRefusal refusal)
    {
        current.ErrorLine = refusal.Line;
        var where = $"{T("line", "línea")} {refusal.Line}";
        var nothing = T("Nothing was sent to the server.", "No se envió nada al servidor.");
        current.Error = refusal.Option is { } option
            ? $"{T("Estimated plan refused", "Plan estimado rechazado")} · {where}\n" +
              T($"The script changes {option}, which could make later batches run. Remove that statement: SQL Studio turns SHOWPLAN_XML on and off itself. {nothing}",
                $"El script cambia {option}, lo que podría ejecutar los lotes siguientes. Quita esa instrucción: SQL Studio activa y desactiva SHOWPLAN_XML por sí mismo. {nothing}")
            : $"{T("Syntax error", "Error de sintaxis")} · {where}\n" +
              (string.IsNullOrEmpty(refusal.Syntax) ? T("Invalid SQL.", "SQL no válido.") : refusal.Syntax) + "\n" +
              T($"The estimated plan needs a script that parses. {nothing}", $"El plan estimado requiere un script sin errores de sintaxis. {nothing}");
    }
}

sealed class Plan
{
    public bool Actual { get; init; }
    public bool TooLarge { get; init; }
    // Raw showplan XML for Copy and Save, within the size limits.
    public string? Xml { get; init; }
    // "invalid" when the XML could not be read. The app words it.
    public string? Error { get; set; }
    public bool Truncated { get; set; }
    public List<PlanStatement> Statements { get; } = [];
}

sealed class PlanStatement
{
    public string Text { get; set; } = "";
    public string Type { get; set; } = "";
    public double? Cost { get; set; }
    public double? Rows { get; set; }
    public List<PlanParameter> Parameters { get; } = [];
    public List<string> Conversions { get; } = [];
    public List<MissingIndex> Missing { get; } = [];
    public List<PlanOperator> Operators { get; } = [];
}

sealed class PlanOperator
{
    public int Depth { get; set; }
    public string Physical { get; set; } = "";
    public string Logical { get; set; } = "";
    public string? Object { get; set; }
    public string? Index { get; set; }
    public string? Alias { get; set; }
    // Estimated rows per execution, and the estimated number of executions.
    public double Rows { get; set; }
    public double Executions { get; set; } = 1;
    // Totals over all threads and executions, in an actual plan.
    public double? ActualRows { get; set; }
    public double? ActualExecutions { get; set; }
    public double Cost { get; set; }
    public bool Spill { get; set; }
    public bool NoJoinPredicate { get; set; }
    // An implicit conversion inside one of its predicates.
    public bool Conversion { get; set; }
}

sealed record PlanParameter(string Name, string? Compiled, string? Runtime);

sealed class MissingIndex
{
    public double Impact { get; set; }
    public string Database { get; set; } = "";
    public string Schema { get; set; } = "";
    public string Table { get; set; } = "";
    public List<string> Equality { get; } = [];
    public List<string> Inequality { get; } = [];
    public List<string> Include { get; } = [];
}

// Why an estimated plan was refused before anything reached the server.
sealed record PlanRefusal(int Line, string? Option, string? Syntax);

static class ShowplanCheck
{
    // SET SHOWPLAN_XML stays ON until a statement sets it OFF. Any of these in
    // the user's script could end it, or change what the session does next.
    const SetOptions Planning = SetOptions.ShowPlanAll | SetOptions.ShowPlanText | SetOptions.ShowPlanXml
        | SetOptions.NoExec | SetOptions.ParseOnly | SetOptions.FmtOnly;
    const SetStatisticsOptions Profiling = SetStatisticsOptions.Xml | SetStatisticsOptions.Profile;

    sealed class Finder : TSqlFragmentVisitor
    {
        public (TSqlFragment Node, string Option)? Found;

        public override void Visit(PredicateSetStatement node)
        {
            var options = node.Options & Planning;
            if (Found == null && options != SetOptions.None) Found = (node, Name(options));
        }

        public override void Visit(SetStatisticsStatement node)
        {
            var options = node.Options & Profiling;
            if (Found == null && options != SetStatisticsOptions.None)
                Found = (node, options.HasFlag(SetStatisticsOptions.Xml) ? "STATISTICS XML" : "STATISTICS PROFILE");
        }

        static string Name(SetOptions options) =>
            options.HasFlag(SetOptions.ShowPlanXml) ? "SHOWPLAN_XML" :
            options.HasFlag(SetOptions.ShowPlanAll) ? "SHOWPLAN_ALL" :
            options.HasFlag(SetOptions.ShowPlanText) ? "SHOWPLAN_TEXT" :
            options.HasFlag(SetOptions.NoExec) ? "NOEXEC" :
            options.HasFlag(SetOptions.ParseOnly) ? "PARSEONLY" : "FMTONLY";
    }

    // Parses every batch and never runs anything. The first batch that does not
    // parse, or that changes a plan option, refuses the whole script.
    public static PlanRefusal? Refusal(IReadOnlyList<Batch> batches)
    {
        foreach (var batch in batches)
        {
            if (batch.Text.Length > 4 * 1024 * 1024 || batch.Text.Contains('\0'))
                return new(batch.Line, null, "");
            var tree = new TSql170Parser(initialQuotedIdentifiers: true).Parse(new StringReader(batch.Text), out var errors);
            if (errors.Count > 0 || tree == null)
            {
                var first = errors.FirstOrDefault();
                return new(batch.Line - 1 + Math.Max(first?.Line ?? 1, 1), null, first?.Message ?? "");
            }
            var finder = new Finder();
            tree.Accept(finder);
            if (finder.Found is var (node, option))
                return new(batch.Line - 1 + Math.Max(node.StartLine, 1), option, null);
        }
        return null;
    }

    public static void Check()
    {
        static PlanRefusal? Of(params string[] sql)
        {
            int line = 1;
            var batches = new List<Batch>();
            foreach (var text in sql)
            {
                batches.Add(new Batch(text, 1, line));
                line += text.Split('\n').Length + 1;
            }
            return Refusal(batches);
        }
        foreach (var (sql, option) in new[]
        {
            ("SET SHOWPLAN_XML OFF", "SHOWPLAN_XML"), ("SET SHOWPLAN_XML ON", "SHOWPLAN_XML"),
            ("SET SHOWPLAN_ALL ON", "SHOWPLAN_ALL"), ("set showplan_text off", "SHOWPLAN_TEXT"),
            ("SET STATISTICS XML ON", "STATISTICS XML"), ("SET STATISTICS PROFILE OFF", "STATISTICS PROFILE"),
            ("SET STATISTICS IO, XML ON", "STATISTICS XML"), ("SET NOEXEC ON", "NOEXEC"),
            ("SET PARSEONLY ON", "PARSEONLY"), ("SET FMTONLY OFF", "FMTONLY"), ("SET NOCOUNT, NOEXEC ON", "NOEXEC"),
            ("IF 1 = 1 SET NOEXEC ON", "NOEXEC"), ("BEGIN TRY SET FMTONLY OFF END TRY BEGIN CATCH END CATCH", "FMTONLY"),
            ("CREATE PROCEDURE p AS SET SHOWPLAN_XML OFF", "SHOWPLAN_XML"),
            ("WHILE 1 = 0 BEGIN SELECT 1; SET\n  SHOWPLAN_XML\n OFF END", "SHOWPLAN_XML")
        })
            if (Of("SELECT 1;", sql) is not { Option: var found, Syntax: null } || found != option)
                throw new InvalidDataException("Showplan check missed: " + sql);
        // Lines count in the whole script: the second batch starts on line 3.
        if (Of("SELECT 1;", "SELECT 2;\nSET SHOWPLAN_XML OFF") is not { Line: 4 })
            throw new InvalidDataException("Showplan check line failed.");
        if (Of("SELECT 1;", "SELECT 2 +") is not { Line: 3, Option: null, Syntax: not null } ||
            Of("SELECT 1;\0") is not { Option: null, Syntax: not null })
            throw new InvalidDataException("Showplan check syntax failed.");
        foreach (var sql in new[]
        {
            "SELECT 1; SET NOCOUNT ON; SET STATISTICS IO, TIME ON;", "CREATE TABLE #p (i int); INSERT #p VALUES (1);",
            "-- SET SHOWPLAN_XML OFF\nSELECT 'SET NOEXEC ON' AS [SET FMTONLY ON]", "/* SET PARSEONLY ON */ SELECT 1"
        })
            if (Of(sql) != null) throw new InvalidDataException("Showplan check refused: " + sql);
        if (Of() != null) throw new InvalidDataException("Showplan check refused an empty script.");
    }
}

static class PlanReader
{
    public const int MaxChars = 8 * 1024 * 1024;

    const int MaxStatements = 2_000;
    const int MaxOperators = 20_000;
    const int MaxItems = 64;
    const int MaxText = 4_000;
    const int MaxName = 512;

    // Never throws. A document that does not read, or that declares a DTD,
    // keeps no tree and reports "invalid".
    public static Plan Parse(string xml, bool actual, int maxChars = MaxChars)
    {
        var plan = new Plan { Actual = actual, Xml = xml };
        try { Read(xml, plan, maxChars); }
        catch (Exception)
        {
            plan.Statements.Clear();
            plan.Truncated = false;
            plan.Error = "invalid";
        }
        return plan;
    }

    static double Number(string? value) =>
        double.TryParse(value, NumberStyles.Float, CultureInfo.InvariantCulture, out var n) && double.IsFinite(n) ? n : 0;

    static double? Optional(string? value) => value == null ? null : Number(value);

    static string Clip(string? value, int limit) => value == null ? "" : value.Length <= limit ? value : value[..limit] + "…";

    static bool Flag(string? value) => value is "1" or "true";

    static void Read(string xml, Plan plan, int maxChars)
    {
        var settings = new XmlReaderSettings
        {
            DtdProcessing = DtdProcessing.Prohibit,
            XmlResolver = null,
            MaxCharactersInDocument = maxChars,
            IgnoreComments = true,
            IgnoreProcessingInstructions = true,
            IgnoreWhitespace = true,
        };
        // Each open element is remembered with its depth. A new element closes
        // every entry at its depth or deeper, so empty elements need no end tag.
        var statements = new List<(PlanStatement Item, int Depth, List<(PlanOperator Op, int Depth)> Ops)>();
        var predicates = new List<int>();
        (MissingIndex Item, int Depth)? missing = null;
        (string Usage, int Depth)? group = null;
        int? parameters = null, warnings = null;
        double impact = 0;
        int operators = 0;
        using var reader = XmlReader.Create(new StringReader(xml), settings);
        while (reader.Read())
        {
            if (reader.NodeType != XmlNodeType.Element) continue;
            int depth = reader.Depth;
            while (statements.Count > 0 && statements[^1].Depth >= depth) statements.RemoveAt(statements.Count - 1);
            foreach (var s in statements)
                while (s.Ops.Count > 0 && s.Ops[^1].Depth >= depth) s.Ops.RemoveAt(s.Ops.Count - 1);
            while (predicates.Count > 0 && predicates[^1] >= depth) predicates.RemoveAt(predicates.Count - 1);
            if (missing?.Depth >= depth) missing = null;
            if (group?.Depth >= depth) group = null;
            if (parameters >= depth) parameters = null;
            if (warnings >= depth) warnings = null;
            var statement = statements.Count > 0 ? statements[^1] : default;
            var open = statement.Ops is { Count: > 0 } ops ? ops[^1] : default;
            var op = open.Op;
            string name = reader.LocalName;
            switch (name)
            {
                case "StmtSimple" or "StmtCond" or "StmtCursor" or "StmtReceive" or "StmtUseDb":
                    var item = new PlanStatement
                    {
                        Text = Clip(reader.GetAttribute("StatementText"), MaxText),
                        Type = Clip(reader.GetAttribute("StatementType"), MaxName),
                        Cost = Optional(reader.GetAttribute("StatementSubTreeCost")),
                        Rows = Optional(reader.GetAttribute("StatementEstRows")),
                    };
                    if (plan.Statements.Count < MaxStatements) plan.Statements.Add(item);
                    else plan.Truncated = true;
                    statements.Add((item, depth, []));
                    break;
                case "RelOp" when statement.Item != null:
                    var next = new PlanOperator
                    {
                        Depth = statement.Ops.Count,
                        Physical = Clip(reader.GetAttribute("PhysicalOp"), MaxName),
                        Logical = Clip(reader.GetAttribute("LogicalOp"), MaxName),
                        Rows = Number(reader.GetAttribute("EstimateRows")),
                        Executions = 1 + Number(reader.GetAttribute("EstimateRebinds")) + Number(reader.GetAttribute("EstimateRewinds")),
                        Cost = Number(reader.GetAttribute("EstimatedTotalSubtreeCost")),
                    };
                    if (operators++ < MaxOperators) statement.Item.Operators.Add(next);
                    else plan.Truncated = true;
                    statement.Ops.Add((next, depth));
                    break;
                case "Object" when op != null && op.Object == null && open.Depth < depth:
                    var table = reader.GetAttribute("Table");
                    if (table == null) break;
                    var schema = reader.GetAttribute("Schema");
                    op.Object = Clip(schema == null ? table : schema + "." + table, MaxName);
                    op.Index = reader.GetAttribute("Index") is { } indexName ? Clip(indexName, MaxName) : null;
                    op.Alias = reader.GetAttribute("Alias") is { } alias ? Clip(alias, MaxName) : null;
                    break;
                case "RunTimeCountersPerThread" when op != null:
                    op.ActualRows = (op.ActualRows ?? 0) + Number(reader.GetAttribute("ActualRows"));
                    op.ActualExecutions = (op.ActualExecutions ?? 0) + Number(reader.GetAttribute("ActualExecutions"));
                    break;
                case "Warnings":
                    warnings = depth;
                    if (op != null && open.Depth == depth - 1 && Flag(reader.GetAttribute("NoJoinPredicate")))
                        op.NoJoinPredicate = true;
                    break;
                case "SpillToTempDb" or "SortSpillDetails" or "HashSpillDetails" or "ExchangeSpillDetails"
                    when op != null && warnings != null:
                    op.Spill = true;
                    break;
                case "PlanAffectingConvert" when statement.Item is { } owner && owner.Conversions.Count < MaxItems:
                    owner.Conversions.Add(Clip(reader.GetAttribute("ConvertIssue") + ": " + reader.GetAttribute("Expression"), MaxName));
                    break;
                case "Predicate" or "SeekPredicates" or "SeekPredicateNew" or "SeekPredicate" or "ProbeResidual" or "Residual"
                    when op != null:
                    predicates.Add(depth);
                    break;
                case "Convert" when op != null && predicates.Count > 0 && Flag(reader.GetAttribute("Implicit")):
                    op.Conversion = true;
                    break;
                case "ScalarOperator" when op != null && predicates.Count > 0 &&
                    reader.GetAttribute("ScalarString")?.Contains("CONVERT_IMPLICIT", StringComparison.Ordinal) == true:
                    op.Conversion = true;
                    break;
                case "MissingIndexGroup":
                    impact = Number(reader.GetAttribute("Impact"));
                    break;
                case "MissingIndex" when statement.Item is { } owner:
                    var suggestion = new MissingIndex
                    {
                        Impact = impact,
                        Database = Clip(reader.GetAttribute("Database"), MaxName),
                        Schema = Clip(reader.GetAttribute("Schema"), MaxName),
                        Table = Clip(reader.GetAttribute("Table"), MaxName),
                    };
                    if (owner.Missing.Count < MaxItems) owner.Missing.Add(suggestion);
                    missing = (suggestion, depth);
                    break;
                case "ColumnGroup" when missing != null:
                    group = (reader.GetAttribute("Usage") ?? "", depth);
                    break;
                case "Column" when missing != null && group != null:
                    var target = missing.Value.Item;
                    var list = group.Value.Usage switch
                    {
                        "EQUALITY" => target.Equality,
                        "INEQUALITY" => target.Inequality,
                        "INCLUDE" => target.Include,
                        _ => null
                    };
                    if (list is { Count: < MaxItems } && reader.GetAttribute("Name") is { } column)
                        list.Add(Clip(column, MaxName));
                    break;
                case "ParameterList":
                    parameters = depth;
                    break;
                case "ColumnReference" when parameters == depth - 1 && statement.Item is { } owner
                    && owner.Parameters.Count < MaxItems:
                    owner.Parameters.Add(new(Clip(reader.GetAttribute("Column"), MaxName),
                        reader.GetAttribute("ParameterCompiledValue") is { } compiled ? Clip(compiled, MaxName) : null,
                        reader.GetAttribute("ParameterRuntimeValue") is { } runtime ? Clip(runtime, MaxName) : null));
                    break;
            }
        }
    }

    const string Estimated = """
        <ShowPlanXML xmlns="http://schemas.microsoft.com/sqlserver/2004/07/showplan" Version="1.599" Build="17.0.4025.3"><BatchSequence><Batch><Statements>
        <StmtSimple StatementText="SELECT o.name FROM sys.objects o JOIN sys.columns c ON c.object_id = o.object_id WHERE o.type = @t" StatementId="1" StatementType="SELECT" StatementSubTreeCost="0.5" StatementEstRows="100">
        <QueryPlan>
        <Warnings><PlanAffectingConvert ConvertIssue="Seek Plan" Expression="CONVERT_IMPLICIT(nvarchar(20),[o].[code],0)=[@t]"/></Warnings>
        <MissingIndexes><MissingIndexGroup Impact="91.5"><MissingIndex Database="[Sales]" Schema="[dbo]" Table="[Orders]"><ColumnGroup Usage="EQUALITY"><Column Name="[CustomerId]" ColumnId="2"/></ColumnGroup><ColumnGroup Usage="INEQUALITY"><Column Name="[OrderDate]" ColumnId="3"/></ColumnGroup><ColumnGroup Usage="INCLUDE"><Column Name="[Total]" ColumnId="4"/><Column Name="[Odd]]Name]" ColumnId="5"/></ColumnGroup></MissingIndex></MissingIndexGroup></MissingIndexes>
        <RelOp NodeId="0" PhysicalOp="Hash Match" LogicalOp="Inner Join" EstimateRows="100" EstimatedTotalSubtreeCost="0.5">
         <OutputList><ColumnReference Table="[o]" Column="name"/></OutputList>
         <Warnings NoJoinPredicate="1"><SpillToTempDb SpillLevel="1" SpilledThreadCount="1"/><HashSpillDetails/></Warnings>
         <Hash>
          <RelOp NodeId="1" PhysicalOp="Clustered Index Scan" LogicalOp="Clustered Index Scan" EstimateRows="10" EstimatedTotalSubtreeCost="0.2"><IndexScan><Object Database="[master]" Schema="[sys]" Table="[sysschobjs]" Index="[clst]" Alias="[o]"/><Predicate><ScalarOperator ScalarString="CONVERT_IMPLICIT(int,[o].[type],0)=(1)"><Convert DataType="int" Implicit="1"/></ScalarOperator></Predicate></IndexScan></RelOp>
          <RelOp NodeId="2" PhysicalOp="Index Seek" LogicalOp="Index Seek" EstimateRows="5" EstimateRebinds="9" EstimateRewinds="0" EstimatedTotalSubtreeCost="0.1"><Unknown future="x"><Nested/></Unknown><IndexScan><Object Database="[master]" Schema="[sys]" Table="[syscolpars]" Index="[nc]" Alias="[c]"/></IndexScan></RelOp>
         </Hash>
        </RelOp>
        <ParameterList><ColumnReference Column="@t" ParameterCompiledValue="N'U'" ParameterRuntimeValue="N'V'"/></ParameterList>
        </QueryPlan></StmtSimple>
        <StmtSimple StatementText="SELECT 1" StatementType="SELECT" StatementSubTreeCost="1e-06"><QueryPlan><RelOp PhysicalOp="Constant Scan" LogicalOp="Constant Scan" EstimateRows="1" EstimatedTotalSubtreeCost="1e-06"/></QueryPlan></StmtSimple>
        </Statements></Batch></BatchSequence></ShowPlanXML>
        """;

    const string Actual = """
        <ShowPlanXML xmlns="http://schemas.microsoft.com/sqlserver/2004/07/showplan"><BatchSequence><Batch><Statements><StmtSimple StatementText="SELECT id FROM t" StatementType="SELECT" StatementSubTreeCost="0.1" StatementEstRows="1"><QueryPlan>
        <RelOp PhysicalOp="Parallelism" LogicalOp="Gather Streams" EstimateRows="1" EstimatedTotalSubtreeCost="0.1"><RunTimeInformation><RunTimeCountersPerThread Thread="0" ActualRows="25" ActualExecutions="1"/></RunTimeInformation>
        <Parallelism><RelOp PhysicalOp="Table Scan" LogicalOp="Table Scan" EstimateRows="1" EstimatedTotalSubtreeCost="0.09"><RunTimeInformation><RunTimeCountersPerThread Thread="1" ActualRows="10" ActualExecutions="1"/><RunTimeCountersPerThread Thread="2" ActualRows="15" ActualExecutions="1"/></RunTimeInformation><TableScan><Object Schema="[dbo]" Table="[t]"/></TableScan></RelOp></Parallelism></RelOp>
        </QueryPlan></StmtSimple></Statements></Batch></BatchSequence></ShowPlanXML>
        """;

    public static void Check()
    {
        static void Ensure(bool ok, string what)
        {
            if (!ok) throw new InvalidDataException("Plan reader check failed: " + what);
        }
        var plan = Parse(Estimated, false);
        Ensure(plan.Error == null && !plan.Truncated && plan.Statements.Count == 2 && plan.Xml == Estimated, "statements");
        var first = plan.Statements[0];
        Ensure(first.Type == "SELECT" && first.Cost == 0.5 && first.Rows == 100 && first.Text.StartsWith("SELECT o.name"), "statement");
        Ensure(first.Conversions is [var convert] && convert.Contains("CONVERT_IMPLICIT") && convert.Contains("Seek Plan"), "conversion");
        Ensure(first.Missing is [{ Impact: 91.5, Database: "[Sales]", Schema: "[dbo]", Table: "[Orders]" } missing] &&
            missing.Equality.SequenceEqual(["[CustomerId]"]) && missing.Inequality.SequenceEqual(["[OrderDate]"]) &&
            missing.Include.SequenceEqual(["[Total]", "[Odd]]Name]"]), "missing index");
        Ensure(first.Parameters is [("@t", "N'U'", "N'V'")], "parameters");
        Ensure(first.Operators.Select(o => o.Depth).SequenceEqual([0, 1, 1]), "depths");
        var (join, scan, seek) = (first.Operators[0], first.Operators[1], first.Operators[2]);
        Ensure(join is { Physical: "Hash Match", Logical: "Inner Join", Rows: 100, Cost: 0.5, NoJoinPredicate: true, Spill: true,
            Conversion: false, Object: null, ActualRows: null }, "join");
        Ensure(scan is { Object: "[sys].[sysschobjs]", Index: "[clst]", Alias: "[o]", Conversion: true, Spill: false,
            NoJoinPredicate: false, Cost: 0.2 }, "scan");
        Ensure(seek is { Executions: 10, Conversion: false, Spill: false, Object: "[sys].[syscolpars]" }, "seek");
        Ensure(plan.Statements[1].Operators is [{ Physical: "Constant Scan", Depth: 0 }], "second statement");

        var actual = Parse(Actual, true);
        Ensure(actual.Actual && actual.Statements[0].Operators is
            [{ ActualRows: 25, ActualExecutions: 1 }, { ActualRows: 25, ActualExecutions: 2, Depth: 1, Object: "[dbo].[t]" }],
            "actual counters");

        // Odd plans never crash: unknown elements, bad numbers and a cut document.
        var odd = Parse("""<ShowPlanXML><Garbage a="1"><RelOp EstimateRows="7"/></Garbage><BatchSequence><Batch><Statements><StmtSimple StatementSubTreeCost="NaN" StatementEstRows="1e400"><QueryPlan><RelOp EstimateRows="abc" EstimatedTotalSubtreeCost="-Infinity" EstimateRebinds="NaN"/></QueryPlan></StmtSimple></Statements></Batch></BatchSequence></ShowPlanXML>""", false);
        Ensure(odd.Error == null && odd.Statements is [{ Operators: [{ Rows: 0, Cost: 0, Executions: 1 }] }], "odd plan");
        JsonSerializer.Serialize(odd, new JsonSerializerOptions(JsonSerializerDefaults.Web));
        foreach (var broken in new[] { "", "<ShowPlanXML><BatchSequence>", "not xml", "<a></b>" })
            Ensure(Parse(broken, false) is { Error: "invalid", Statements: [] }, "broken: " + broken);

        // A DTD, an external entity or an entity expansion is refused, never resolved.
        foreach (var hostile in new[]
        {
            """<?xml version="1.0"?><!DOCTYPE ShowPlanXML [<!ENTITY xxe SYSTEM "file:///C:/Windows/win.ini">]><ShowPlanXML><BatchSequence><Batch><Statements><StmtSimple StatementText="&xxe;"/></Statements></Batch></BatchSequence></ShowPlanXML>""",
            """<!DOCTYPE x [<!ENTITY a "aaaaaaaaaa"><!ENTITY b "&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;"><!ENTITY c "&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;">]><ShowPlanXML><BatchSequence><Batch><Statements><StmtSimple StatementText="&c;"/></Statements></Batch></BatchSequence></ShowPlanXML>""",
            """<!DOCTYPE ShowPlanXML SYSTEM "http://127.0.0.1:9/plan.dtd"><ShowPlanXML/>"""
        })
            Ensure(Parse(hostile, false) is { Error: "invalid", Statements: [] }, "DTD");
        // The document limit holds for the reader, not only for the column read.
        Ensure(Parse(Estimated, false, 200) is { Error: "invalid", Statements: [] }, "size limit");
    }
}
