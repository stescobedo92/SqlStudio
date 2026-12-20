using System.Data;
using System.Data.Common;
using System.Data.SqlTypes;
using System.Globalization;
using System.Text.RegularExpressions;
using Microsoft.Data.SqlClient;
using Microsoft.Data.Sqlite;

// A value the user gave in the parameters dialog. Batches lists the batches,
// by position, whose command gets it: those that use the variable.
record QueryParameter(string Name, string Type, string? Value, int[]? Batches);

// Binds the parameters of an editor run as real parameters of each batch's
// command. A value is always data: it never becomes part of the SQL text.
// On SQL Server, SqlClient sends such a batch through sp_executesql. Every
// value is checked against its type before the first batch runs.
static partial class QueryParameters
{
    public const int MaxParameters = 100;
    public const int MaxValue = 64 * 1024;

    // A value converted for its type, ready for the command of each batch.
    public sealed record Prepared(string Name, int[] Batches, Func<DbParameter> Create);

    [GeneratedRegex(@"\A@[\p{L}_#][\p{L}\p{Nd}_#$@]{0,126}\z", RegexOptions.CultureInvariant)]
    private static partial Regex Name();

    [GeneratedRegex(@"\A(?<name>int|bigint|bit|date|datetime2|uniqueidentifier)\z|\A(?:decimal|numeric)\((?<p>[0-9]{1,2}),(?<s>[0-9]{1,2})\)\z|\A(?<text>nvarchar|varchar)\((?<n>[0-9]{1,4}|max)\)\z",
        RegexOptions.CultureInvariant | RegexOptions.IgnoreCase)]
    private static partial Regex TypeName();

    [GeneratedRegex(@"\A[+-]?(?<int>[0-9]*)(?:\.(?<frac>[0-9]*))?\z", RegexOptions.CultureInvariant)]
    private static partial Regex Number();

    static readonly string[] DateTimeFormats = [.. new[] { " ", "T" }.SelectMany(sep =>
        new[] { $"yyyy-MM-dd{sep}HH:mm", $"yyyy-MM-dd{sep}HH:mm:ss" }
            .Concat(Enumerable.Range(1, 7).Select(n => $"yyyy-MM-dd{sep}HH:mm:ss." + new string('f', n)))), "yyyy-MM-dd"];

    public static bool IsDate(string text) =>
        DateTime.TryParseExact(text, "yyyy-MM-dd", CultureInfo.InvariantCulture, DateTimeStyles.None, out _);

    public static bool IsDateTime(string text) =>
        DateTime.TryParseExact(text, DateTimeFormats, CultureInfo.InvariantCulture, DateTimeStyles.None, out _);

    // Checks every parameter and converts its value. Throws with a message
    // that names the parameter when one does not fit, before anything runs.
    public static List<Prepared> Prepare(QueryParameter[]? parameters, bool sqlite, Func<string, string, string> T)
    {
        var list = new List<Prepared>();
        if (parameters is not { Length: > 0 }) return list;
        if (parameters.Length > MaxParameters)
            throw new ArgumentException(T($"Use up to {MaxParameters} parameters.", $"Usa hasta {MaxParameters} parámetros."));
        foreach (var p in parameters)
        {
            if (!Name().IsMatch(p.Name ?? ""))
                throw new ArgumentException(T("Invalid parameter name: ", "Nombre de parámetro no válido: ") + p.Name);
            if (list.Any(q => string.Equals(q.Name, p.Name, sqlite ? StringComparison.Ordinal : StringComparison.OrdinalIgnoreCase)))
                throw new ArgumentException(T("Repeated parameter: ", "Parámetro repetido: ") + p.Name);
            var compact = string.Concat((p.Type ?? "").Where(c => !char.IsWhiteSpace(c)));
            var type = TypeName().Match(compact);
            if (!type.Success)
                throw new ArgumentException($"{p.Name}: " + T("unsupported type ", "tipo no admitido ") + p.Type);
            if (p.Value is { Length: > MaxValue })
                throw new ArgumentException($"{p.Name}: " + T("keep the value under 64 KiB.", "limita el valor a 64 KiB."));
            list.Add(new(p.Name!, p.Batches ?? [], Convert(p, type, sqlite, T)));
        }
        return list;
    }

    static Func<DbParameter> Convert(QueryParameter p, Match type, bool sqlite, Func<string, string, string> T)
    {
        string name = p.Name;
        string Problem(string en, string es) => $"{name}: {T(en, es)}";
        string? raw = p.Value;
        string? value = raw;
        if (type.Groups["name"].Success || type.Groups["p"].Success) value = raw?.Trim();

        if (type.Groups["text"].Success)
        {
            bool national = type.Groups["text"].Value.Equals("nvarchar", StringComparison.OrdinalIgnoreCase);
            string n = type.Groups["n"].Value;
            int size = n.Equals("max", StringComparison.OrdinalIgnoreCase) ? -1 : int.Parse(n, CultureInfo.InvariantCulture);
            if (size == 0 || size > (national ? 4000 : 8000))
                throw new ArgumentException(Problem("unsupported length.", "longitud no admitida."));
            if (size > 0 && value != null && value.Length > size)
                throw new ArgumentException(Problem($"use up to {size} characters.", $"usa hasta {size} caracteres."));
            return sqlite
                ? () => new SqliteParameter(name, SqliteType.Text) { Value = (object?)value ?? DBNull.Value }
                : () => new SqlParameter(name, national ? SqlDbType.NVarChar : SqlDbType.VarChar, size) { Value = (object?)value ?? DBNull.Value };
        }
        if (type.Groups["p"].Success)
        {
            byte precision = byte.Parse(type.Groups["p"].Value, CultureInfo.InvariantCulture);
            byte scale = byte.Parse(type.Groups["s"].Value, CultureInfo.InvariantCulture);
            if (precision is < 1 or > 38 || scale > precision)
                throw new ArgumentException(Problem("unsupported precision or scale.", "precisión o escala no admitida."));
            object number = DBNull.Value;
            if (value != null)
            {
                var digits = Number().Match(value);
                bool fits = digits.Success && (digits.Groups["int"].Length + digits.Groups["frac"].Length) > 0
                    && digits.Groups["int"].Value.TrimStart('0').Length <= precision - scale
                    && digits.Groups["frac"].Value.TrimEnd('0').Length <= scale;
                if (!fits)
                    throw new ArgumentException(Problem(
                        $"enter a number with up to {precision - scale} digits before the point and {scale} after it.",
                        $"escribe un número con hasta {precision - scale} dígitos antes del punto y {scale} después."));
                // SqlDecimal keeps all 38 digits. It wants a digit on each side of the point.
                string plain = value.TrimStart('+');
                if (plain.StartsWith('.')) plain = "0" + plain;
                else if (plain.StartsWith("-.", StringComparison.Ordinal)) plain = "-0" + plain[1..];
                if (plain.EndsWith('.')) plain += "0";
                number = sqlite
                    ? double.Parse(plain, NumberStyles.AllowLeadingSign | NumberStyles.AllowDecimalPoint, CultureInfo.InvariantCulture)
                    : SqlDecimal.Parse(plain);
            }
            return sqlite
                ? () => new SqliteParameter(name, SqliteType.Real) { Value = number }
                : () => new SqlParameter(name, SqlDbType.Decimal) { Precision = precision, Scale = scale, Value = number };
        }
        object converted = DBNull.Value;
        var kind = type.Groups["name"].Value.ToLowerInvariant();
        if (value != null)
        {
            converted = kind switch
            {
                "int" => int.TryParse(value, NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out var i) ? i
                    : throw new ArgumentException(Problem($"enter a whole number from {int.MinValue} to {int.MaxValue}.",
                        $"escribe un número entero de {int.MinValue} a {int.MaxValue}.")),
                "bigint" => long.TryParse(value, NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out var l) ? l
                    : throw new ArgumentException(Problem($"enter a whole number from {long.MinValue} to {long.MaxValue}.",
                        $"escribe un número entero de {long.MinValue} a {long.MaxValue}.")),
                "bit" => value.ToLowerInvariant() switch
                {
                    "1" or "true" => true,
                    "0" or "false" => false,
                    _ => throw new ArgumentException(Problem("enter 1, 0, true or false.", "escribe 1, 0, true o false."))
                },
                "date" => DateTime.TryParseExact(value, "yyyy-MM-dd", CultureInfo.InvariantCulture, DateTimeStyles.None, out var d) ? d
                    : throw new ArgumentException(Problem("enter a date as YYYY-MM-DD.", "escribe una fecha como AAAA-MM-DD.")),
                "datetime2" => DateTime.TryParseExact(value, DateTimeFormats, CultureInfo.InvariantCulture, DateTimeStyles.None, out var t) ? t
                    : throw new ArgumentException(Problem("enter a date and time as YYYY-MM-DD HH:MM:SS.",
                        "escribe fecha y hora como AAAA-MM-DD HH:MM:SS.")),
                _ => Guid.TryParseExact(value, "D", out var g) || Guid.TryParseExact(value, "B", out g) ? g
                    : throw new ArgumentException(Problem("enter a uniqueidentifier such as 6F9619FF-8B86-D011-B42D-00C04FC964FF.",
                        "escribe un uniqueidentifier como 6F9619FF-8B86-D011-B42D-00C04FC964FF."))
            };
        }
        if (sqlite)
        {
            // SQLite keeps dates and identifiers as text, and booleans as integers.
            object stored = converted switch
            {
                DateTime day when kind == "date" => day.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture),
                DateTime dt => dt.ToString("yyyy-MM-dd HH:mm:ss.FFFFFFF", CultureInfo.InvariantCulture).TrimEnd('.'),
                Guid g => g.ToString("D"),
                bool b => b ? 1L : 0L,
                int i => (long)i,
                var other => other
            };
            var affinity = kind is "int" or "bigint" or "bit" ? SqliteType.Integer : SqliteType.Text;
            return () => new SqliteParameter(name, affinity) { Value = stored };
        }
        var sqlType = kind switch
        {
            "int" => SqlDbType.Int,
            "bigint" => SqlDbType.BigInt,
            "bit" => SqlDbType.Bit,
            "date" => SqlDbType.Date,
            "datetime2" => SqlDbType.DateTime2,
            _ => SqlDbType.UniqueIdentifier
        };
        return () =>
        {
            var parameter = new SqlParameter(name, sqlType) { Value = converted };
            if (sqlType == SqlDbType.DateTime2) parameter.Scale = 7;
            return parameter;
        };
    }

    // Adds the parameters of the batch at `index` to its command.
    public static void Bind(DbCommand command, IReadOnlyList<Prepared> parameters, int index)
    {
        foreach (var p in parameters)
            if (p.Batches.Contains(index)) command.Parameters.Add(p.Create());
    }

    // Offline check in the packaged runtime, run by --check-auth.
    public static void Check()
    {
        static string T(string en, string es) => en;
        static bool Refused(params QueryParameter[] p)
        {
            try { Prepare(p, false, T); return false; }
            catch (ArgumentException) { return true; }
        }
        var ok = Prepare([
            new("@n", "int", " 42 ", [0]), new("@m", "decimal(5, 2)", "-123.40", [0, 1]),
            new("@s", "nvarchar(4)", "año!", [1]), new("@d", "date", null, [0]),
            new("@t", "datetime2", "2026-12-01T08:30:15.1234567", [0]), new("@b", "BIT", "TRUE", [0]),
            new("@g", "uniqueidentifier", "{6F9619FF-8B86-D011-B42D-00C04FC964FF}", [0])], false, T);
        using var command = new SqlCommand("SELECT 1");
        Bind(command, ok, 1);
        if (ok.Count != 7 || command.Parameters.Count != 2 || command.CommandText != "SELECT 1"
            || ((SqlParameter)command.Parameters[0]).Precision != 5 || (string)command.Parameters[1].Value! != "año!"
            || !Refused(new QueryParameter("@n", "int", "2147483648", [0])) || !Refused(new QueryParameter("@n", "float", "1", [0]))
            || !Refused(new QueryParameter("@n; DROP TABLE t", "int", "1", [0])) || !Refused(new QueryParameter("@s", "nvarchar(3)", "four", [0]))
            || !Refused(new QueryParameter("@d", "date", "2026-02-30", [0])) || !Refused(new QueryParameter("@m", "decimal(5,2)", "1234", [0])))
            throw new InvalidDataException("Parameter binding check failed.");
    }
}
