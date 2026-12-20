using System.Data.Common;
using System.Globalization;
using Microsoft.Data.SqlClient;

// Export all rows inside an editor run. Each result set is read once: every
// row goes to the export file in full, and the first rows also fill the grid
// as in any other run, within its usual limits.
sealed partial class Session
{
    ExportSink? exporting;
    long exportReported;

    void ExportSet(DbDataReader reader, DbConnection conn, bool browse, CancellationToken token)
    {
        var sink = exporting!;
        // KeyInfo appends hidden key columns after the visible ones. The file,
        // like the grid, holds only the columns the query returns.
        int all = reader.VisibleFieldCount;
        var names = Enumerable.Range(0, all).Select(i =>
            string.IsNullOrEmpty(reader.GetName(i)) ? $"{T("Column", "Columna")} {i + 1}" : reader.GetName(i)).ToArray();
        var sqlTypes = reader is SqlDataReader ? Enumerable.Range(0, all).Select(reader.GetDataTypeName).ToArray() : null;
        bool shown = current.Sets.Count < 32 && budget > 0;
        if (!shown) Message(T("Result limit reached.", "Se alcanzó el límite de resultados visibles."));
        int columns = Math.Min(all, 256);
        var rows = new List<string?[]>();
        var kinds = new List<string>();
        var cells = new string?[all];
        var types = new char[all];
        var binary = new bool[all];
        var gridTypes = new char[columns];
        cellTruncated = false;
        bool truncated = columns < all;
        // Which table the grid may edit, as for any other editor run.
        var candidate = browse && shown ? Edits.Candidate(reader, columns) : null;
        sink.Begin(names);
        while (reader.Read())
        {
            token.ThrowIfCancellationRequested();
            for (int i = 0; i < all; i++) cells[i] = FullCell(reader, i, types, binary, sqlTypes?[i]);
            sink.Row(cells, types);
            if (shown && rows.Count < 1000 && budget > 0)
            {
                var row = new string?[columns];
                for (int i = 0; i < columns; i++)
                {
                    gridTypes[i] = types[i];
                    row[i] = cells[i] is { } value ? GridText(value, binary[i]) : null;
                    // A shortened value is not the stored one: `t` keeps the grid from editing it.
                    if (shortened) (gridTypes[i], shortened) = ('t', false);
                    budget -= (row[i]?.Length ?? 0) + 16;
                }
                rows.Add(row);
                kinds.Add(new string(gridTypes));
                if (progress && current.Sets.Count == 0 && (rows.Count == 16 || watch.ElapsedMilliseconds >= 150))
                {
                    progress = false;
                    publish(new Reply { Partial = true, Connected = true, Database = conn.Database,
                        Elapsed = watch.ElapsedMilliseconds, Sets = { new(names[..columns], rows, kinds, true) } });
                }
            }
            else if (shown) truncated = true;
            if (watch.ElapsedMilliseconds - exportReported >= 250)
            {
                exportReported = watch.ElapsedMilliseconds;
                publish(new Reply { Partial = true, Exported = sink.Progress() });
            }
        }
        sink.End();
        publish(new Reply { Partial = true, Exported = sink.Progress() });
        if (!shown) return;
        if (cellTruncated) Message(T("Long values were shortened in result ", "Se acortaron valores largos en el resultado ") + (current.Sets.Count + 1) + ".");
        current.Sets.Add(new(names[..columns], rows, kinds, truncated || cellTruncated));
        candidates?.Add(candidate);
    }

    // The whole value, formatted as the grid formats it but never shortened.
    static string? FullCell(DbDataReader reader, int i, char[] types, bool[] binary, string? type)
    {
        types[i] = 's';
        binary[i] = false;
        if (reader.IsDBNull(i)) return null;
        if (reader is SqlDataReader sql && type is "decimal" or "numeric")
        {
            types[i] = 'n';
            return sql.GetSqlDecimal(i).ToString();
        }
        var raw = reader.GetValue(i);
        types[i] = raw switch
        {
            bool => 'b',
            byte or short or int or long or decimal or double or float => 'n',
            _ => 's'
        };
        if (raw is byte[] data)
        {
            binary[i] = true;
            return "0x" + Convert.ToHexString(data);
        }
        return raw switch
        {
            DateTime date => date.ToString("yyyy-MM-dd HH:mm:ss.fffffff", CultureInfo.InvariantCulture),
            DateTimeOffset offset => offset.ToString("O", CultureInfo.InvariantCulture),
            var item => Convert.ToString(item, CultureInfo.InvariantCulture) ?? ""
        };
    }

    // What the grid shows of a full value: the same limits as ReadCell.
    string GridText(string value, bool binary)
    {
        if (binary)
        {
            if (value.Length <= 2 + CellLimit) return value;
            cellTruncated = shortened = true;
            return string.Concat(value.AsSpan(0, 2 + CellLimit), "…");
        }
        return value.Length > CellLimit ? Shorten(value) : value;
    }

    string Size(long bytes)
    {
        var culture = CultureInfo.GetCultureInfo(spanish ? "es" : "en");
        return bytes switch
        {
            < 1024 => $"{bytes} B",
            < 1024 * 1024 => (bytes / 1024.0).ToString("0.#", culture) + " KB",
            < 1024L * 1024 * 1024 => (bytes / 1024.0 / 1024).ToString("0.#", culture) + " MB",
            _ => (bytes / 1024.0 / 1024 / 1024).ToString("0.##", culture) + " GB",
        };
    }

    void FinishExport(ExportSink sink)
    {
        var culture = CultureInfo.GetCultureInfo(spanish ? "es" : "en");
        if (sink.Sets == 0)
        {
            Message(T("The script returned no result sets, so nothing was exported.",
                "El script no devolvió conjuntos de resultados, así que no se exportó nada."));
            return;
        }
        var notes = new List<string>();
        var report = sink.Commit(notes);
        current.Exported = report;
        var files = report.Files.Count == 1 ? T("1 file", "1 archivo") : T($"{report.Files.Count} files", $"{report.Files.Count} archivos");
        Message(T($"Exported {report.Rows.ToString("N0", culture)} rows to {files} · {Size(report.Bytes)}",
            $"Se exportaron {report.Rows.ToString("N0", culture)} filas a {files} · {Size(report.Bytes)}"));
        foreach (var file in report.Files)
            Message($"  {file.Path} · {file.Rows.ToString("N0", culture)} {T("rows", "filas")} · {Size(file.Bytes)}");
        foreach (var note in notes) Message(note);
    }

    // After an error or a cancellation, the files written so far are deleted.
    void AbandonExport(ExportSink sink)
    {
        bool done = current.Exported?.Done == true;
        long rows = sink.Rows;
        sink.Dispose();
        if (done || sink.Sets == 0) return;
        current.Exported = new Exported { Rows = rows, Sets = sink.Sets };
        Message(T("The export stopped before the end, so SQL Studio deleted its partial file. Nothing was written.",
            "La exportación se detuvo antes de terminar, así que SQL Studio borró el archivo parcial. No se escribió nada."));
    }
}
