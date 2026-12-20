using Microsoft.SqlServer.TransactSql.ScriptDom;

record Formatted(string? Text, string? Skipped);

// Format SQL only parses and regenerates text, it never runs anything. ScriptDom
// lays out each batch, then the result keeps every significant token of the
// input in order. Only whitespace and the case of keywords may change. A batch
// with comments, which the generator drops, or one that cannot meet that rule
// stays exactly as typed.
static class Formatter
{
    static readonly (TSqlTokenType, TSqlTokenType)[] Synonyms =
    [
        (TSqlTokenType.Tran, TSqlTokenType.Transaction),
        (TSqlTokenType.Exec, TSqlTokenType.Execute),
        (TSqlTokenType.Proc, TSqlTokenType.Procedure)
    ];

    static SqlScriptGeneratorOptions Options() => new()
    {
        KeywordCasing = KeywordCasing.Uppercase,
        IndentationSize = 4,
        IncludeSemicolons = true,
        AlignClauseBodies = false,
        AsKeywordOnOwnLine = false,
        NewLineBeforeFromClause = true,
        NewLineBeforeWhereClause = true,
        NewLineBeforeGroupByClause = true,
        NewLineBeforeHavingClause = true,
        NewLineBeforeOrderByClause = true,
        NewLineBeforeJoinClause = true,
        NewLineBeforeOffsetClause = true,
        NewLineBeforeOutputClause = true,
        NewLineBeforeWindowClause = true,
        MultilineSelectElementsList = true,
        MultilineWherePredicatesList = true,
        MultilineSetClauseItems = true,
        MultilineInsertSourcesList = true,
        MultilineInsertTargetsList = false
    };

    // Identifiers, literals, numbers and variables must keep their exact text.
    static bool Exact(TSqlTokenType type) => type is TSqlTokenType.Identifier or TSqlTokenType.QuotedIdentifier
        or TSqlTokenType.AsciiStringOrQuotedIdentifier or TSqlTokenType.AsciiStringLiteral
        or TSqlTokenType.UnicodeStringLiteral or TSqlTokenType.Variable or TSqlTokenType.Integer
        or TSqlTokenType.Numeric or TSqlTokenType.Real or TSqlTokenType.Money or TSqlTokenType.HexLiteral;

    static bool Layout(TSqlTokenType type) => type is TSqlTokenType.WhiteSpace or TSqlTokenType.EndOfFile;

    static bool Same(TSqlParserToken a, TSqlParserToken b) => a.TokenType == b.TokenType &&
        (Exact(a.TokenType) ? a.Text == b.Text : string.Equals(a.Text, b.Text, StringComparison.OrdinalIgnoreCase));

    static TSqlFragment? Parse(string text, out IList<ParseError> errors) =>
        new TSql170Parser(initialQuotedIdentifiers: true).Parse(new StringReader(text), out errors);

    static List<TSqlParserToken> Significant(TSqlFragment tree) =>
        tree.ScriptTokenStream.Where(t => !Layout(t.TokenType)).ToList();

    /// The second text holds the same significant tokens as the first, in order,
    /// apart from whitespace and keyword case. Comments count as tokens.
    public static bool Equivalent(string before, string after)
    {
        var a = Parse(before, out var e1);
        var b = Parse(after, out var e2);
        if (a == null || b == null || e1.Count > 0 || e2.Count > 0) return false;
        var x = Significant(a);
        var y = Significant(b);
        return x.Count == y.Count && x.Zip(y).All(p => Same(p.First, p.Second));
    }

    /// Formats each batch, or returns the first parse error with its line in the script.
    public static List<Formatted> Format(IReadOnlyList<Batch> batches, out (int Line, string? Message)? error)
    {
        error = null;
        var results = new List<Formatted>();
        foreach (var batch in batches)
        {
            var tree = Parse(batch.Text, out var errors);
            if (errors.Count > 0 || tree == null)
            {
                var first = errors.FirstOrDefault();
                error = (batch.Line - 1 + Math.Max(first?.Line ?? 1, 1), first?.Message);
                return [];
            }
            results.Add(FormatBatch(batch.Text, tree));
        }
        return results;
    }

    static Formatted FormatBatch(string input, TSqlFragment tree)
    {
        if (tree.ScriptTokenStream.Any(t => t.TokenType is TSqlTokenType.SingleLineComment or TSqlTokenType.MultilineComment))
            return new(null, "comments");
        if (tree is not TSqlScript { Batches: [var batch] }) return new(null, "tokens");
        // The generator slows down sharply on a batch with many statements,
        // so it lays out one statement at a time. Align restores the semicolons.
        var generator = new Sql170ScriptGenerator(Options());
        var parts = new List<string>(batch.Statements.Count);
        foreach (var statement in batch.Statements)
        {
            generator.GenerateScript(statement, out var part);
            parts.Add(part.Trim());
        }
        var layout = Parse(string.Join("\n\n", parts), out var errors);
        if (layout == null || errors.Count > 0) return new(null, "tokens");
        var text = Align(Significant(tree), layout.ScriptTokenStream.Where(t => t.TokenType != TSqlTokenType.EndOfFile).ToList());
        return text != null && Equivalent(input, text) ? new(text, null) : new(null, "tokens");
    }

    // Walk the generator's tokens against the input. Restore the input's spelling
    // of identifiers, literal prefixes and keyword synonyms, drop keywords and
    // semicolons the generator added and put back those it left out. Whatever
    // this produces must still pass Equivalent, which decides. The result is
    // built in a new list so a long batch takes linear time.
    static string? Align(List<TSqlParserToken> input, List<TSqlParserToken> output)
    {
        var result = new List<TSqlParserToken>(output.Count + 16);
        int i = 0, j = 0;
        while (true)
        {
            while (j < output.Count && Layout(output[j].TokenType)) result.Add(output[j++]);
            bool more = j < output.Count;
            if (!more && i == input.Count) break;
            if (more && i < input.Count)
            {
                var (a, b) = (input[i], output[j]);
                if (Same(a, b) || Respell(a, b))
                {
                    result.Add(Same(a, b) ? b : new TSqlParserToken(a.TokenType, Exact(a.TokenType) ? a.Text : a.Text.ToUpperInvariant()));
                    (i, j) = (i + 1, j + 1);
                    continue;
                }
                var next = Next(output, j);
                bool extra = !Exact(b.TokenType) && next < output.Count && Same(a, output[next]);
                bool missing = !Exact(a.TokenType) && i + 1 < input.Count && Same(input[i + 1], b);
                if (extra || !missing && !Exact(b.TokenType)) j = Skip(result, output, j);
                else if (Exact(a.TokenType)) return null;
                else Append(result, input[i++]);
            }
            else if (more)
            {
                if (Exact(output[j].TokenType)) return null;
                j = Skip(result, output, j);
            }
            else if (Exact(input[i].TokenType)) return null;
            else Append(result, input[i++]);
        }
        // Whitespace tokens never sit inside a literal, so trimming them is safe.
        var text = new System.Text.StringBuilder();
        var space = new System.Text.StringBuilder();
        foreach (var token in result.Append(new TSqlParserToken(TSqlTokenType.EndOfFile, "")))
        {
            if (token.TokenType == TSqlTokenType.WhiteSpace)
            {
                space.Append(token.Text);
                continue;
            }
            text.Append(TrimLines(space.ToString().Replace("\r\n", "\n").Replace('\r', '\n'))).Append(token.Text);
            space.Clear();
        }
        return text.ToString().Trim();
    }

    static int Next(List<TSqlParserToken> tokens, int j)
    {
        for (int k = j + 1; k < tokens.Count; k++)
            if (!Layout(tokens[k].TokenType)) return k;
        return tokens.Count;
    }

    static bool Respell(TSqlParserToken a, TSqlParserToken b)
    {
        if (Synonyms.Contains((a.TokenType, b.TokenType)) || Synonyms.Contains((b.TokenType, a.TokenType)))
            return true;
        if (a.TokenType != b.TokenType || a.Text.Length != b.Text.Length) return false;
        return a.TokenType switch
        {
            TSqlTokenType.Identifier => string.Equals(a.Text, b.Text, StringComparison.OrdinalIgnoreCase),
            TSqlTokenType.UnicodeStringLiteral => a.Text[1..] == b.Text[1..],
            _ => false
        };
    }

    static bool Space(TSqlParserToken t) => t.TokenType == TSqlTokenType.WhiteSpace && !t.Text.Contains('\n');

    // Leaves out the generator's token at j and one space beside it. Returns
    // the position after what it skipped.
    static int Skip(List<TSqlParserToken> result, List<TSqlParserToken> output, int j)
    {
        if (j + 1 < output.Count && Space(output[j + 1])) return j + 2;
        if (result.Count > 0 && Space(result[^1])) result.RemoveAt(result.Count - 1);
        return j + 1;
    }

    // Puts back a keyword or semicolon of the input that the generator left out.
    static void Append(List<TSqlParserToken> result, TSqlParserToken token)
    {
        var copy = new TSqlParserToken(token.TokenType, token.Text.ToUpperInvariant());
        if (token.TokenType == TSqlTokenType.Semicolon)
        {
            // A terminator belongs right after the statement, before the line break.
            int at = result.Count;
            while (at > 0 && result[at - 1].TokenType == TSqlTokenType.WhiteSpace) at--;
            result.Insert(at, copy);
            return;
        }
        // Spaces on both sides keep the keyword from joining a neighbour.
        if (result.Count > 0 && result[^1].TokenType != TSqlTokenType.WhiteSpace)
            result.Add(new(TSqlTokenType.WhiteSpace, " "));
        result.Add(copy);
        result.Add(new(TSqlTokenType.WhiteSpace, " "));
    }

    static string TrimLines(string space)
    {
        var lines = space.Split('\n');
        for (int k = 0; k < lines.Length - 1; k++) lines[k] = "";
        return string.Join('\n', lines);
    }

    public static void Check()
    {
        static Formatted One(string sql) => Format([new Batch(sql, 1, 1)], out _)[0];
        // A layout change keeps literals, the N prefix, identifiers and numbers.
        var formatted = One("select a, b c, N'ñ' n, n'x' from [dbo].[t] t join dbo.u on t.id=u.id where x != 1.50 order by a desc");
        if (formatted.Text != "SELECT a,\n       b c,\n       N'ñ' n,\n       n'x'\nFROM [dbo].[t] t\n     JOIN\n     dbo.u\n     ON t.id = u.id\nWHERE x != 1.50\nORDER BY a DESC")
            throw new InvalidDataException("SQL format check failed.");
        if (One("begin tran; delete from t where id = 1; commit").Text != "BEGIN TRAN;\n\nDELETE FROM t\nWHERE id = 1;\n\nCOMMIT" ||
            One(";with c as (select 1 n) select n from c").Text != ";WITH c\nAS (SELECT 1 n)\nSELECT n\nFROM c" ||
            One("select CAST(x as int) from t").Text != "SELECT CAST (x AS int)\nFROM t")
            throw new InvalidDataException("SQL format spelling check failed.");
        // Comments are dropped by the generator, so their batch stays as typed.
        if (One("select 1 -- note").Skipped != "comments" || One("/* a */ select 1").Skipped != "comments")
            throw new InvalidDataException("SQL format comment check failed.");
        // The generator rewrites `alias = value` as `value AS alias`, which moves tokens.
        if (One("select total = 1 from t") is not { Text: null, Skipped: "tokens" })
            throw new InvalidDataException("SQL format token check failed.");
        // A parse error anywhere leaves everything unchanged and names its line.
        if (Format([new Batch("select 1", 1, 1), new Batch("select\nfrom", 1, 3)], out var error).Count != 0 ||
            error is not { Line: 4 })
            throw new InvalidDataException("SQL format error check failed.");
        if (!Equivalent("select a from t", "SELECT a\nFROM t") || Equivalent("select 'a'", "select 'b'") ||
            Equivalent("select N'a'", "select 'a'") || Equivalent("select A from t", "select a from t") ||
            Equivalent("select 1.50", "select 1.5") || Equivalent("select a from t where not b = 1", "select a from t where b = 1") ||
            Equivalent("select a b", "select a AS b") || Equivalent("select 1 -- x", "select 1") ||
            Equivalent("select 1", "select 1 -- x") || Equivalent("select 1 +", "select 1 +"))
            throw new InvalidDataException("SQL format comparison check failed.");
    }
}
