using System.Globalization;
using System.IO.Compression;
using System.Text;
using System.Text.RegularExpressions;
using System.Xml;

// Query → Export all rows. Every row of every result set of an editor run is
// written straight to disk, with no grid limit. Files are written under a
// hidden temporary name in the target folder and moved into place only when
// the whole run succeeds. A failed or cancelled run deletes them.
sealed record ExportTarget(string Path, string Format);

sealed class ExportedFile
{
    public string Path { get; set; } = "";
    public long Rows { get; set; }
    public long Bytes { get; set; }
}

// Progress while the run lasts, and the final report.
sealed class Exported
{
    public long Rows { get; set; }
    public long Bytes { get; set; }
    public int Sets { get; set; }
    public bool Done { get; set; }
    public List<ExportedFile> Files { get; } = [];
}

interface ISetWriter : IDisposable
{
    void Row(string?[] cells, char[] kinds);
    long Bytes { get; }
}

static class CsvFormat
{
    // Exactly the rules of `table()` in src/actions/files.rs: every field in
    // quotes, quotes doubled, NULL as the text NULL, CRLF after each row, and a
    // leading = + - or @, after any whitespace or quotes, neutralized with an
    // apostrophe unless the whole text is a number as Rust parses one.
    public static bool Formula(string text)
    {
        int i = 0;
        while (i < text.Length && (char.IsWhiteSpace(text[i]) || text[i] == '"')) i++;
        return i < text.Length && text[i] is '=' or '+' or '-' or '@' && !RustFloat(text);
    }

    // The grammar of Rust's f64::from_str, case-insensitive and without spaces:
    // an optional sign, then inf, infinity, nan or digits with an optional
    // point and exponent.
    public static bool RustFloat(string text)
    {
        int i = 0;
        if (i < text.Length && text[i] is '+' or '-') i++;
        var rest = text.AsSpan(i);
        if (rest.Equals("inf", StringComparison.OrdinalIgnoreCase) || rest.Equals("infinity", StringComparison.OrdinalIgnoreCase)
            || rest.Equals("nan", StringComparison.OrdinalIgnoreCase))
            return true;
        int whole = 0, fraction = 0;
        while (i < text.Length && char.IsAsciiDigit(text[i])) { i++; whole++; }
        if (i < text.Length && text[i] == '.')
        {
            i++;
            while (i < text.Length && char.IsAsciiDigit(text[i])) { i++; fraction++; }
        }
        if (whole + fraction == 0) return false;
        if (i < text.Length && text[i] is 'e' or 'E')
        {
            i++;
            if (i < text.Length && text[i] is '+' or '-') i++;
            int exponent = 0;
            while (i < text.Length && char.IsAsciiDigit(text[i])) { i++; exponent++; }
            if (exponent == 0) return false;
        }
        return i == text.Length;
    }

    public static void Cell(TextWriter output, string text, bool first)
    {
        if (!first) output.Write(',');
        output.Write('"');
        if (Formula(text)) output.Write('\'');
        output.Write(text.Replace("\"", "\"\""));
        output.Write('"');
    }

    public static void Line(TextWriter output, IReadOnlyList<string?> cells)
    {
        for (int i = 0; i < cells.Count; i++) Cell(output, cells[i] ?? "NULL", i == 0);
        output.Write("\r\n");
    }
}

// Counts what reaches the file, for progress and the final size.
sealed class CountingStream(Stream inner) : Stream
{
    public long Written { get; private set; }
    public override bool CanRead => false;
    public override bool CanSeek => false;
    public override bool CanWrite => true;
    public override long Length => Written;
    public override long Position { get => Written; set => throw new NotSupportedException(); }
    public override void Flush() => inner.Flush();
    public override int Read(byte[] buffer, int offset, int count) => throw new NotSupportedException();
    public override long Seek(long offset, SeekOrigin origin) => throw new NotSupportedException();
    public override void SetLength(long value) => throw new NotSupportedException();
    public override void Write(byte[] buffer, int offset, int count)
    {
        inner.Write(buffer, offset, count);
        Written += count;
    }
    public override void Write(ReadOnlySpan<byte> buffer)
    {
        inner.Write(buffer);
        Written += buffer.Length;
    }
    protected override void Dispose(bool disposing)
    {
        if (disposing) inner.Dispose();
        base.Dispose(disposing);
    }
}

sealed class CsvWriter : ISetWriter
{
    readonly CountingStream file;
    readonly StreamWriter output;

    public CsvWriter(Stream stream, string[] columns)
    {
        file = new CountingStream(stream);
        output = new StreamWriter(file, new UTF8Encoding(false), 64 * 1024);
        CsvFormat.Line(output, columns);
    }

    public long Bytes => file.Written;
    public void Row(string?[] cells, char[] kinds) => CsvFormat.Line(output, cells);
    public void Dispose() => output.Dispose();
}

static class JsonFormat
{
    // As serde_json writes a string: the two-character escapes and \u00xx in
    // lowercase for other control characters. Everything else stays as is.
    public static void String(TextWriter output, string text)
    {
        output.Write('"');
        for (int i = 0; i < text.Length; i++)
        {
            char c = text[i];
            switch (c)
            {
                case '"': output.Write("\\\""); break;
                case '\\': output.Write("\\\\"); break;
                case '\b': output.Write("\\b"); break;
                case '\f': output.Write("\\f"); break;
                case '\n': output.Write("\\n"); break;
                case '\r': output.Write("\\r"); break;
                case '\t': output.Write("\\t"); break;
                case < ' ': output.Write("\\u00"); output.Write(((int)c).ToString("x2", CultureInfo.InvariantCulture)); break;
                // A lone surrogate is not text: it becomes the replacement character.
                case >= '\uD800' and <= '\uDBFF' when i + 1 < text.Length && char.IsLowSurrogate(text[i + 1]):
                    output.Write(c);
                    output.Write(text[++i]);
                    break;
                case >= '\uD800' and <= '\uDFFF': output.Write('\uFFFD'); break;
                default: output.Write(c); break;
            }
        }
        output.Write('"');
    }

    static readonly Regex Number = new(@"\A-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?\z",
        RegexOptions.CultureInvariant | RegexOptions.NonBacktracking);

    // A JSON number serde_json would accept: the grammar, and a finite value.
    public static bool IsNumber(string text) =>
        text.Length <= 1024 && Number.IsMatch(text)
        && double.TryParse(text, NumberStyles.Float, CultureInfo.InvariantCulture, out var value) && double.IsFinite(value);

    // Copy JSON's names: a repeated column gets _2, _3 and so on.
    public static string[] Keys(IEnumerable<string> columns)
    {
        var used = new HashSet<string>(StringComparer.Ordinal);
        var keys = new List<string>();
        foreach (var name in columns)
        {
            var key = name;
            for (int n = 2; !used.Add(key); n++) key = $"{name}_{n}";
            keys.Add(key);
        }
        return [.. keys];
    }

    public static void Value(TextWriter output, string? value, char kind)
    {
        switch (value, kind)
        {
            case (null, _): output.Write("null"); break;
            case ("True" or "true", 'b'): output.Write("true"); break;
            case ("False" or "false", 'b'): output.Write("false"); break;
            case (var n, 'n') when IsNumber(n!): output.Write(n); break;
            default: String(output, value!); break;
        }
    }
}

// The layout of Copy JSON: an array of objects, two spaces per level.
sealed class JsonWriter : ISetWriter
{
    readonly CountingStream file;
    readonly StreamWriter output;
    readonly string[] keys;
    long rows;

    public JsonWriter(Stream stream, string[] columns)
    {
        file = new CountingStream(stream);
        output = new StreamWriter(file, new UTF8Encoding(false), 64 * 1024);
        keys = [.. JsonFormat.Keys(columns).Select(key =>
        {
            var text = new StringWriter();
            JsonFormat.String(text, key);
            return text.ToString();
        })];
        output.Write('[');
    }

    public long Bytes => file.Written;

    public void Row(string?[] cells, char[] kinds)
    {
        if (rows++ != 0) output.Write(',');
        output.Write("\n  {");
        for (int i = 0; i < keys.Length; i++)
        {
            if (i != 0) output.Write(',');
            output.Write("\n    ");
            output.Write(keys[i]);
            output.Write(": ");
            JsonFormat.Value(output, cells[i], kinds[i]);
        }
        output.Write("\n  }");
    }

    public void Dispose()
    {
        if (rows != 0) output.Write('\n');
        output.Write(']');
        output.Dispose();
    }
}

// A minimal Office Open XML workbook with System.IO.Compression only. Text is
// always an inline string, never a formula or a shared formula, so nothing in
// a cell is ever evaluated. Numbers that Excel holds exactly are numbers.
sealed class XlsxWriter : IDisposable
{
    public const int MaxRows = 1_048_576;
    public const int MaxText = 32_767;
    const string Main = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";

    readonly CountingStream file;
    readonly ZipArchive zip;
    readonly List<string> sheets = [];
    readonly HashSet<string> used = new(StringComparer.OrdinalIgnoreCase);
    readonly string stem;
    StreamWriter? sheet;
    string[] header = [];
    int row;
    public int Shortened { get; private set; }

    public XlsxWriter(Stream stream, string stem)
    {
        file = new CountingStream(stream);
        zip = new ZipArchive(file, ZipArchiveMode.Create, leaveOpen: false);
        this.stem = stem;
    }

    public long Bytes => file.Written;

    public void Begin(string[] columns)
    {
        header = columns;
        Open();
    }

    void Open()
    {
        End();
        var name = SheetName(stem, sheets.Count + 1, used);
        sheets.Add(name);
        var entry = zip.CreateEntry($"xl/worksheets/sheet{sheets.Count}.xml", CompressionLevel.Fastest);
        sheet = new StreamWriter(entry.Open(), new UTF8Encoding(false), 64 * 1024);
        sheet.Write($"""<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="{Main}"><sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews><sheetData>""");
        row = 0;
        Line(header, null, true);
    }

    public void Row(string?[] cells, char[] kinds)
    {
        // A sheet holds 1,048,576 rows. A larger set goes on in a new sheet.
        if (row == MaxRows) Open();
        Line(cells, kinds, false);
    }

    void Line(string?[] cells, char[]? kinds, bool bold)
    {
        var output = sheet!;
        row++;
        output.Write("<row r=\"");
        output.Write(row.ToString(CultureInfo.InvariantCulture));
        output.Write("\">");
        for (int i = 0; i < cells.Length; i++)
        {
            var value = cells[i];
            if (value == null) continue;
            var reference = Column(i) + row.ToString(CultureInfo.InvariantCulture);
            char kind = kinds?[i] ?? 's';
            if (kind == 'n' && ExactNumber(value))
                output.Write($"<c r=\"{reference}\"><v>{value}</v></c>");
            else if (kind == 'b' && value is "True" or "False" or "true" or "false")
                output.Write($"<c r=\"{reference}\" t=\"b\"><v>{(value is "True" or "true" ? 1 : 0)}</v></c>");
            else
            {
                output.Write($"<c r=\"{reference}\" t=\"inlineStr\"{(bold ? " s=\"1\"" : "")}><is><t xml:space=\"preserve\">");
                if (value.Length > MaxText)
                {
                    Shortened++;
                    value = value[..(char.IsHighSurrogate(value[MaxText - 1]) ? MaxText - 1 : MaxText)];
                }
                output.Write(Text(value));
                output.Write("</t></is></c>");
            }
        }
        output.Write("</row>");
    }

    void End()
    {
        if (sheet == null) return;
        sheet.Write("</sheetData></worksheet>");
        sheet.Dispose();
        sheet = null;
    }

    // A1, B1 … Z1, AA1 and so on.
    public static string Column(int index)
    {
        var name = new StringBuilder();
        for (int n = index + 1; n > 0; n = (n - 1) / 26) name.Insert(0, (char)('A' + (n - 1) % 26));
        return name.ToString();
    }

    static readonly Regex NumberText = new(@"\A-?[0-9]+(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?\z",
        RegexOptions.CultureInvariant | RegexOptions.NonBacktracking);

    // A value Excel stores without losing a digit: at most 15 significant
    // digits and a finite double. Longer decimals and bigints stay text.
    public static bool ExactNumber(string value)
    {
        if (value.Length > 64 || !NumberText.IsMatch(value)) return false;
        if (!double.TryParse(value, NumberStyles.Float, CultureInfo.InvariantCulture, out var number) || !double.IsFinite(number))
            return false;
        var mantissa = value.TrimStart('-');
        int e = mantissa.IndexOfAny(['e', 'E']);
        if (e >= 0) mantissa = mantissa[..e];
        var digits = mantissa.Replace(".", "").TrimStart('0').TrimEnd('0');
        return digits.Length <= 15;
    }

    static readonly Regex Escaped = new("_x[0-9A-Fa-f]{4}_", RegexOptions.CultureInvariant | RegexOptions.NonBacktracking);

    // XML text for a cell. Characters XML cannot hold use the _xHHHH_ form,
    // and text that already looks like that form keeps its underscore.
    public static string Text(string value)
    {
        var text = new StringBuilder(value.Length + 16);
        for (int i = 0; i < value.Length; i++)
        {
            char c = value[i];
            if (c == '_' && i + 7 <= value.Length && Escaped.IsMatch(value.AsSpan(i, 7))) text.Append("_x005F_");
            else if (c == '&') text.Append("&amp;");
            else if (c == '<') text.Append("&lt;");
            else if (c == '>') text.Append("&gt;");
            else if (char.IsHighSurrogate(c) && i + 1 < value.Length && char.IsLowSurrogate(value[i + 1]))
            {
                text.Append(c).Append(value[++i]);
            }
            else if (char.IsSurrogate(c)) text.Append('\uFFFD');
            else if (c is '\t' or '\n' or '\r' || XmlConvert.IsXmlChar(c)) text.Append(c);
            else text.Append("_x").Append(((int)c).ToString("X4", CultureInfo.InvariantCulture)).Append('_');
        }
        return text.ToString();
    }

    static string Attribute(string value) => Text(value).Replace("\"", "&quot;");

    // Excel's rules: up to 31 characters, none of \ / ? * [ ] :, no
    // apostrophe at either end, not History, and unique without case.
    public static string SheetName(string stem, int index, ISet<string> used)
    {
        var clean = new string([.. stem.Select(c => c is '\\' or '/' or '?' or '*' or '[' or ']' or ':' || char.IsControl(c) ? '_' : c)])
            .Trim().Trim('\'').Trim();
        if (clean.Length == 0) clean = "Sheet";
        if (clean.Equals("History", StringComparison.OrdinalIgnoreCase)) clean += "_";
        for (int n = index; ; n++)
        {
            var suffix = n > 1 ? $" ({n})" : "";
            int room = 31 - suffix.Length;
            var head = clean.Length <= room ? clean : clean[..(char.IsHighSurrogate(clean[room - 1]) ? room - 1 : room)];
            var name = head.TrimEnd('\'').TrimEnd() + suffix;
            if (name.Length == 0) name = "Sheet" + suffix;
            if (used.Add(name)) return name;
        }
    }

    public void Dispose()
    {
        End();
        // The workbook needs at least one sheet.
        if (sheets.Count == 0)
        {
            header = [];
            Open();
            End();
        }
        Part("[Content_Types].xml", """<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>"""
            + string.Concat(sheets.Select((_, i) => $"""<Override PartName="/xl/worksheets/sheet{i + 1}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"""))
            + "</Types>");
        Part("_rels/.rels", """<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>""");
        Part("xl/workbook.xml", $"""<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="{Main}" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets>"""
            + string.Concat(sheets.Select((name, i) => $"""<sheet name="{Attribute(name)}" sheetId="{i + 1}" r:id="rId{i + 1}"/>"""))
            + "</sheets></workbook>");
        Part("xl/_rels/workbook.xml.rels", """<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"""
            + string.Concat(sheets.Select((_, i) => $"""<Relationship Id="rId{i + 1}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet{i + 1}.xml"/>"""))
            + $"""<Relationship Id="rId{sheets.Count + 1}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>""");
        Part("xl/styles.xml", $"""<?xml version="1.0" encoding="UTF-8" standalone="yes"?><styleSheet xmlns="{Main}"><fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="11"/><name val="Calibri"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1"/></cellXfs><cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles></styleSheet>""");
        zip.Dispose();
    }

    void Part(string name, string xml)
    {
        using var output = new StreamWriter(zip.CreateEntry(name, CompressionLevel.Fastest).Open(), new UTF8Encoding(false));
        output.Write(xml);
    }
}

// One export: the files of a run, from the first result set to the move.
sealed class ExportSink : IDisposable
{
    public const string Partial = ".sqlstudio-partial";
    readonly string target, folder, name, stem, extension, format;
    readonly Func<string, string, string> t;
    readonly List<(string Temp, long Rows)> parts = [];
    ISetWriter? set;
    XlsxWriter? book;
    long setRows, closedBytes;
    bool committed;
    public long Rows { get; private set; }
    public int Sets { get; private set; }

    ExportSink(string target, string format, Func<string, string, string> t)
    {
        this.target = target;
        this.format = format;
        this.t = t;
        folder = System.IO.Path.GetDirectoryName(target)!;
        name = System.IO.Path.GetFileName(target);
        stem = System.IO.Path.GetFileNameWithoutExtension(target);
        extension = System.IO.Path.GetExtension(target);
    }

    // The path comes from the save dialog. It must be a full path to a file in
    // a folder that exists, and the format one of the three the app offers.
    public static ExportSink Open(ExportTarget request, Func<string, string, string> t)
    {
        var path = request.Path ?? "";
        if (request.Format is not ("csv" or "xlsx" or "json"))
            throw new InvalidOperationException(t("Unknown export format.", "Formato de exportación desconocido."));
        if (path.Length is 0 or > 4096 || path.Contains('\0') || !System.IO.Path.IsPathFullyQualified(path)
            || System.IO.Path.GetFileName(path).Length == 0 || Directory.Exists(path))
            throw new InvalidOperationException(t("Choose a file to export to.", "Elige un archivo para exportar."));
        var folder = System.IO.Path.GetDirectoryName(path);
        if (string.IsNullOrEmpty(folder) || !Directory.Exists(folder))
            throw new InvalidOperationException(t("The export folder does not exist.", "La carpeta de exportación no existe."));
        return new ExportSink(System.IO.Path.GetFullPath(path), request.Format, t);
    }

    FileStream Temporary()
    {
        var temp = System.IO.Path.Combine(folder, $".{name}.{Guid.NewGuid():N}{Partial}");
        var stream = new FileStream(temp, FileMode.CreateNew, FileAccess.Write, FileShare.None, 64 * 1024);
        try { File.SetAttributes(temp, FileAttributes.Hidden); } catch (IOException) { }
        parts.Add((temp, 0));
        return stream;
    }

    public void Begin(string[] columns)
    {
        Sets++;
        setRows = 0;
        if (format == "xlsx")
        {
            book ??= new XlsxWriter(Temporary(), stem);
            book.Begin(columns);
            return;
        }
        var stream = Temporary();
        set = format == "csv" ? new CsvWriter(stream, columns) : new JsonWriter(stream, columns);
    }

    public void Row(string?[] cells, char[] kinds)
    {
        if (book != null) book.Row(cells, kinds);
        else set!.Row(cells, kinds);
        Rows++;
        setRows++;
    }

    public void End()
    {
        if (set != null)
        {
            set.Dispose();
            closedBytes += set.Bytes;
            set = null;
        }
        if (book == null) parts[^1] = (parts[^1].Temp, setRows);
        else parts[^1] = (parts[^1].Temp, parts[^1].Rows + setRows);
    }

    public long Bytes => closedBytes + (set?.Bytes ?? 0) + (book?.Bytes ?? 0);

    public Exported Progress() => new() { Rows = Rows, Bytes = Bytes, Sets = Sets };

    // Moves each finished file into place. The first is the file the user
    // chose, and the save dialog asked before replacing it. Further files get
    // -2, -3 … and never replace a file that already exists.
    public Exported Commit(List<string> messages)
    {
        if (book != null)
        {
            book.Dispose();
            closedBytes = new FileInfo(parts[0].Temp).Length;
            if (book.Shortened > 0)
                messages.Add(t($"{book.Shortened} values were longer than Excel's 32,767-character cell limit and were cut. CSV and JSON keep them whole.",
                    $"{book.Shortened} valores superaban el límite de 32.767 caracteres por celda de Excel y se recortaron. CSV y JSON los conservan completos."));
            book = null;
        }
        var report = new Exported { Rows = Rows, Sets = Sets, Done = true };
        for (int i = 0; i < parts.Count; i++)
        {
            var final = i == 0 ? target : Free(i + 1);
            var bytes = new FileInfo(parts[i].Temp).Length;
            File.SetAttributes(parts[i].Temp, FileAttributes.Normal);
            File.Move(parts[i].Temp, final, overwrite: i == 0);
            report.Files.Add(new ExportedFile { Path = final, Rows = parts[i].Rows, Bytes = bytes });
            report.Bytes += bytes;
        }
        committed = true;
        parts.Clear();
        return report;
    }

    string Free(int number)
    {
        var path = System.IO.Path.Combine(folder, $"{stem}-{number}{extension}");
        for (int n = 2; File.Exists(path) || Directory.Exists(path); n++)
            path = System.IO.Path.Combine(folder, $"{stem}-{number} ({n}){extension}");
        return path;
    }

    // Deletes whatever was not moved into place: after an error, a cancelled
    // run or a run that returned no rows to export.
    public void Dispose()
    {
        try { set?.Dispose(); } catch (Exception) { }
        try { book?.Dispose(); } catch (Exception) { }
        set = null;
        book = null;
        if (committed) return;
        foreach (var (temp, _) in parts)
        {
            try { File.Delete(temp); } catch (Exception) { }
        }
        parts.Clear();
    }

    public static void Check()
    {
        static void Ensure(bool ok, string what)
        {
            if (!ok) throw new InvalidDataException("Export check failed: " + what);
        }
        static string Csv(params string?[][] rows)
        {
            var text = new StringWriter();
            foreach (var row in rows) CsvFormat.Line(text, row);
            return text.ToString();
        }
        // The neutralization of table(), numbers as Rust parses them included.
        foreach (var number in new[] { "-32", "+1", "-1e5", "-.5", "-5.", "-inf", "+NaN", "-Infinity", "-0", "+1E+20" })
            Ensure(!CsvFormat.Formula(number), "number " + number);
        foreach (var formula in new[] { "=1+1", "+cmd", "-x", "@SUM(A1)", " =x", "\"=x\"", "\t-1", "- 1", "-e5", "-1e", "-infinit", "--1", "-1_0", "\u3000=1" })
            Ensure(CsvFormat.Formula(formula), "formula " + formula);
        Ensure(Csv(["A", "B"], ["a,\"b\"", "=1+1"], [null, "-32"]) == "\"A\",\"B\"\r\n\"a,\"\"b\"\"\",\"'=1+1\"\r\n\"NULL\",\"-32\"\r\n", "csv");

        // JSON as Copy JSON writes it: repeated names, types and escapes.
        Ensure(JsonFormat.Keys(["id", "id", "id_2"]).SequenceEqual(["id", "id_2", "id_2_2"]), "json keys");
        var json = new MemoryStream();
        using (var writer = new JsonWriter(json, ["a", "b", "c", "d"]))
        {
            writer.Row(["0012", "12", "True", "1e400"], ['s', 'n', 'b', 'n']);
            writer.Row([null, "León\n\"\\\u0001\uD800", "maybe", "98765432109876543210.0100"], ['s', 's', 'b', 'n']);
        }
        Ensure(Encoding.UTF8.GetString(json.ToArray()) ==
            "[\n  {\n    \"a\": \"0012\",\n    \"b\": 12,\n    \"c\": true,\n    \"d\": \"1e400\"\n  },\n  {\n    \"a\": null,\n    \"b\": \"León\\n\\\"\\\\\\u0001\uFFFD\",\n    \"c\": \"maybe\",\n    \"d\": 98765432109876543210.0100\n  }\n]", "json");
        var empty = new MemoryStream();
        new JsonWriter(empty, ["a"]).Dispose();
        Ensure(Encoding.UTF8.GetString(empty.ToArray()) == "[]", "empty json");

        // XLSX: text is never a formula, numbers keep their digits, names are valid.
        Ensure(XlsxWriter.Column(0) == "A" && XlsxWriter.Column(25) == "Z" && XlsxWriter.Column(26) == "AA" && XlsxWriter.Column(16383) == "XFD", "columns");
        Ensure(XlsxWriter.ExactNumber("123.4500") && XlsxWriter.ExactNumber("-0.5") && XlsxWriter.ExactNumber("1E+20")
            && XlsxWriter.ExactNumber("1000000000000000000") && !XlsxWriter.ExactNumber("9007199254740993")
            && !XlsxWriter.ExactNumber("98765432109876543210.0100") && !XlsxWriter.ExactNumber("NaN")
            && !XlsxWriter.ExactNumber("1e400") && !XlsxWriter.ExactNumber("=1+1") && !XlsxWriter.ExactNumber(" 1"), "numbers");
        Ensure(XlsxWriter.Text("<a & b>\u0001_x0041_\uDC00\t") == "&lt;a &amp; b&gt;_x0001__x005F_x0041_\uFFFD\t", "cell text");
        var names = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        Ensure(XlsxWriter.SheetName("'Sales [2026]: Q1/Q2?*'", 1, names) == "Sales _2026__ Q1_Q2__", "sheet name");
        Ensure(XlsxWriter.SheetName("history", 1, names) == "history_", "reserved sheet name");
        Ensure(XlsxWriter.SheetName("SALES _2026__ Q1_Q2__", 1, names) == "SALES _2026__ Q1_Q2__ (2)", "unique sheet name");
        Ensure(XlsxWriter.SheetName(new string('x', 40), 3, names) == new string('x', 27) + " (3)", "long sheet name");
        Ensure(XlsxWriter.SheetName("''", 1, names) == "Sheet", "empty sheet name");

        var stream = new MemoryStream();
        var book = new XlsxWriter(stream, "Orders");
        book.Begin(["Name", "Total", "Paid", "Big"]);
        book.Row(["=HYPERLINK(\"http://x\")", "12.5", "True", "98765432109876543210"], ['s', 'n', 'b', 'n']);
        book.Row([null, "-3", "False", new string('é', XlsxWriter.MaxText + 5)], ['s', 'n', 'b', 's']);
        book.Begin(["Only"]);
        book.Dispose();
        using var zip = new ZipArchive(new MemoryStream(stream.ToArray()), ZipArchiveMode.Read);
        string Read(string part)
        {
            using var reader = new StreamReader(zip.GetEntry(part)!.Open());
            return reader.ReadToEnd();
        }
        var sheet = Read("xl/worksheets/sheet1.xml");
        Ensure(!sheet.Contains("<f>") && !sheet.Contains("<f ") && sheet.Contains("<t xml:space=\"preserve\">=HYPERLINK(\"http://x\")</t>"), "formula as text");
        Ensure(sheet.Contains("<c r=\"B2\"><v>12.5</v></c>") && sheet.Contains("<c r=\"C2\" t=\"b\"><v>1</v></c>")
            && sheet.Contains("<c r=\"D2\" t=\"inlineStr\"><is><t xml:space=\"preserve\">98765432109876543210</t>"), "typed cells");
        Ensure(!sheet.Contains("r=\"A3\"") && sheet.Contains("<c r=\"B3\"><v>-3</v></c>"), "null cell");
        Ensure(book.Shortened == 1 && sheet.Contains(new string('é', XlsxWriter.MaxText) + "</t>"), "cell limit");
        Ensure(Read("xl/workbook.xml").Contains("<sheet name=\"Orders\" sheetId=\"1\" r:id=\"rId1\"/><sheet name=\"Orders (2)\" sheetId=\"2\" r:id=\"rId2\"/>"), "sheets");
        Ensure(Read("[Content_Types].xml").Contains("/xl/worksheets/sheet2.xml") && Read("xl/worksheets/sheet2.xml").Contains("<t xml:space=\"preserve\">Only</t>"), "second sheet");
        foreach (var part in new[] { "[Content_Types].xml", "_rels/.rels", "xl/workbook.xml", "xl/_rels/workbook.xml.rels", "xl/styles.xml", "xl/worksheets/sheet1.xml" })
            new XmlDocument().LoadXml(Read(part));

        // The files appear only when the run succeeds. Otherwise nothing stays behind.
        var folder = Directory.CreateTempSubdirectory("sqlstudio-export-check").FullName;
        try
        {
            static string T(string en, string es) => en;
            var target = System.IO.Path.Combine(folder, "Orders.csv");
            File.WriteAllText(System.IO.Path.Combine(folder, "Orders-2.csv"), "keep");
            using (var cancelled = Open(new ExportTarget(target, "csv"), T))
            {
                cancelled.Begin(["a"]);
                cancelled.Row(["1"], ['n']);
            }
            Ensure(Directory.GetFiles(folder).Length == 1, "cancel cleanup");
            File.WriteAllText(target, "old");
            using (var sink = Open(new ExportTarget(target, "csv"), T))
            {
                sink.Begin(["a"]);
                sink.Row(["1"], ['n']);
                sink.End();
                sink.Begin(["b"]);
                sink.End();
                var report = sink.Commit([]);
                Ensure(report is { Rows: 1, Sets: 2, Done: true, Files.Count: 2 } && report.Files[1].Path.EndsWith("Orders-2 (2).csv"), "commit");
            }
            Ensure(File.ReadAllText(target) == "\"a\"\r\n\"1\"\r\n" && File.ReadAllText(System.IO.Path.Combine(folder, "Orders-2.csv")) == "keep", "files");
            Ensure(!Directory.GetFiles(folder).Any(f => f.EndsWith(Partial)), "no partial files");
            foreach (var bad in new[] { new ExportTarget("relative.csv", "csv"), new ExportTarget(target, "exe"), new ExportTarget(folder, "csv"),
                new ExportTarget(System.IO.Path.Combine(folder, "missing", "x.csv"), "csv") })
            {
                try { Open(bad, T).Dispose(); Ensure(false, "refused " + bad.Path); }
                catch (InvalidOperationException) { }
            }
        }
        finally { Directory.Delete(folder, true); }
    }
}
