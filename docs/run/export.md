---
title: Export all rows
description: Run a script and write every row of every result set to a CSV, Excel (.xlsx) or JSON file, with no 1,000-row limit. Learn what each format writes, how the file is created safely, and how the Production guard and query history apply.
---

# Export all rows

The results grid keeps the first 1,000 rows of each result set. **Export all rows** runs your script and writes **every** row of **every** result set straight to a file, while the grid still shows the first rows as usual.

**What you'll learn**

- How to export to CSV, Excel or JSON.
- What each format writes, and how text that looks like a formula stays text.
- How SQL Studio creates the file, and what happens when you cancel.
- Why an export is an ordinary run: the run gate, the Production guard, the query history and the transaction check all apply.

::: tip Export all rows or CSV?
The **CSV** button in the results bar and **Query → Export to CSV…** save the rows already loaded in the grid, without running anything again. **Export all rows** runs the script and writes every row it returns.
:::

## Export a query

1. Write the query, or select the part of the script you want.
2. Press **Ctrl+Shift+E**, or choose **Query → Export all rows…**.
3. Choose a format: **CSV (.csv)**, **Excel workbook (.xlsx)** or **JSON (.json)**. SQL Studio remembers your choice until you close it.
4. Choose **Choose file…** and pick a name and a folder. If the file already exists, the save dialog asks whether to replace it.
5. The script runs. The results bar and the status bar show how many rows have been written so far.

![The Export all rows dialog with the CSV, Excel workbook and JSON formats](/screenshots/en/export-dialog.png)

Nothing runs before you choose the file. **Cancel**, or **Esc** in the dialog, closes it and leaves your script untouched.

### While the export runs

The results bar shows the file name, the rows written and the size so far, for example *Exporting to OrderLines.xlsx · 112,000 rows written · 4.1 MB*. The grid fills with the first rows as in any run.

![An export in progress, with the rows written so far in the results bar](/screenshots/en/export-progress.png)

Press **Esc** or the cancel button (red square) in the toolbar to cancel. SQL Studio stops the query and deletes the partial file: nothing is written.

### When it finishes

The results bar and the status bar show the total, for example *Exported 400,000 rows · OrderLines.xlsx · 15.2 MB*. **Messages** lists the full path, the rows and the size of each file.

![A finished export with its row count, file and size in the results bar](/screenshots/en/export-done.png)

## Formats

| Format | One result set | Several result sets |
| --- | --- | --- |
| **CSV** | `Orders.csv` | One file per set: `Orders.csv`, `Orders-2.csv`, `Orders-3.csv`… |
| **Excel workbook** | One sheet | One sheet per set in the same workbook |
| **JSON** | `Orders.json` | One file per set: `Orders.json`, `Orders-2.json`… |

A further file such as `Orders-2.csv` never replaces a file that already exists. If that name is taken, SQL Studio uses the next free one, such as `Orders-2 (2).csv`, and **Messages** names it.

### CSV

CSV files follow exactly the rules of **Copy** and the **CSV** button:

- UTF-8 without a byte order mark, and CRLF after each row.
- The first row holds the column names.
- Every field is in double quotes, and a quote inside a value is doubled.
- `NULL` is written as the text `NULL`.
- Text that a spreadsheet would evaluate starts with an apostrophe: a value that, ignoring leading spaces and quotes, starts with `=`, `+`, `-` or `@` and is not a number. `=HYPERLINK("…")` becomes `'=HYPERLINK("…")`, while `-32` and `+1.5` stay numbers. Column names get the same treatment.

### Excel workbook (.xlsx)

- Each result set gets its own sheet, named after the file, such as `Orders` and `Orders (2)`. Characters Excel does not allow in a sheet name become `_`.
- The first row holds the column names in bold and stays visible while you scroll.
- **Text is never a formula.** Every text value is stored as text, so Excel shows `=1+1` as it is and never evaluates it. SQL Studio writes no formulas at all.
- Numbers are stored as numbers when Excel can hold them exactly, up to 15 significant digits. Longer values, such as a `decimal(38, 10)` or a large `bigint`, are stored as text so no digit is lost.
- `bit` values are stored as TRUE and FALSE.
- Dates and times are stored as text, in the same format as the grid, for example `2026-12-18 09:30:00.0000000`.
- `NULL` leaves the cell empty.
- A sheet holds up to 1,048,576 rows. A larger result set continues on another sheet with the same column names.
- A cell holds up to 32,767 characters. A longer value is cut at that length and **Messages** says how many were cut. CSV and JSON keep long values whole.

### JSON

The file has the same layout as **Copy JSON**: an array with one object per row, indented with two spaces.

- Numbers and `bit` values keep their type: `12.50`, `true`, `false`. Decimals keep all their digits.
- `NULL` becomes `null`. Dates, times, `uniqueidentifier` values and binary values (`0x…`) are strings.
- When two columns have the same name, the second becomes `name_2`, the third `name_3`, and so on.

## How the file is written

1. Before anything runs, the driver checks that the path is a full path to a file in a folder that exists.
2. During the run, rows go to a hidden temporary file **in the same folder**, named like `.Orders.csv.<random>.sqlstudio-partial`.
3. Only when the whole run succeeds does SQL Studio move the file into place under the name you chose. The save dialog already asked before replacing an existing file.
4. If the run fails, you cancel it or the script returns no result sets, SQL Studio deletes the temporary files and writes nothing. **Messages** says so.

If SQL Studio itself stops during an export, for example because you pressed **Esc** twice and closed the session, it deletes the partial file when it notices. A hidden `.sqlstudio-partial` file left after a crash can be deleted safely.

## An export is a run

Export all rows executes your SQL exactly like **Execute**:

- On SQL Server, the [T-SQL analysis](/editor/analysis) reads the script first. An `UPDATE` or `DELETE` without `WHERE` asks **Run without WHERE?**, and a script it can't read asks **Run without a check?**. Cancel and nothing is exported. See [UPDATE or DELETE without WHERE](/run/production#update-or-delete-without-where).
- On a **Production** connection, SQL Studio checks the script first. Unless every statement only reads, it asks **Run on Production?**, and the export starts only after **Run on Production**. Cancel that question and nothing is exported. See [Production guard](/run/production).
- A script that uses `@variables` it never declares asks for their values first, and the file holds only the rows they select. The values go to the server as parameters, never as SQL. Cancel and nothing is exported. See [Query parameters](/run/parameters#export-all-rows-and-refresh).
- The run is recorded in the [query history](/run/history).
- Afterwards SQL Studio reads `@@TRANCOUNT`, so an open transaction shows its badge as usual. See [Transactions](/run/transactions).
- **Include actual plan** and **I/O and time statistics** keep working.
- While [grid changes](/run/edit-data) wait in the tab, the export is refused with **Apply or revert the grid changes first.**, as **Execute** is.
- The file holds exactly the columns the query returns: the hidden key columns SQL Server adds so the grid can [edit rows](/run/edit-data) never reach it.

An export is bound to the exact statements you chose it for, which are the statements the run gate and the Production guard check and hand on. Only the run that Export all rows starts carries it: pressing **F5** later, **Refresh** in the grid, running another script or a query from the AI chat never writes to the export file, even when the export's own run never started.

**Limit simple SELECT \*** never applies to an export: a plain `SELECT * FROM table` writes all its rows.

## Example

On a test server, for example [LocalDB](/tutorials/localdb), run this once with **F5**. It creates 50,000 orders in a temporary table that disappears when the session ends (`GENERATE_SERIES` needs SQL Server 2022 or later):

```sql
CREATE TABLE #Orders (Id int NOT NULL PRIMARY KEY, OrderDate date NOT NULL,
    Status varchar(12) NOT NULL, Total decimal(10, 2) NOT NULL);
INSERT INTO #Orders (Id, OrderDate, Status, Total)
SELECT value, DATEADD(day, -(value % 365), '2026-12-18'),
    CASE WHEN value % 4 = 0 THEN 'Shipped' ELSE 'Delivered' END, 10 + value % 990
FROM GENERATE_SERIES(1, 50000);
```

Then write the export query in a new tab:

```sql
SELECT Id, OrderDate, Status, Total
FROM #Orders
ORDER BY Id;
```

Press **Ctrl+Shift+E**, choose **Excel workbook (.xlsx)**, then **Choose file…** and save `Orders.xlsx`. The grid shows the first 1,000 rows and the workbook holds all 50,000.

## Troubleshooting

| Message | What it means |
| --- | --- |
| **Choose a file to export to.** | The path is not a full path to a file. Choose the file again. |
| **The export folder does not exist.** | The folder was removed or renamed after you chose it. |
| **The script returned no result sets, so nothing was exported.** | The script only changed data or printed messages. |
| **The export stopped before the end, so SQL Studio deleted its partial file. Nothing was written.** | The run failed or you cancelled it. **Messages** shows the error. |
| **Wait for the running query to finish.** | The connection runs a query. One operation runs per connection at a time. |

## Next steps

- [Work with results](/run/results)
- [Production guard](/run/production)
- [Limits](/reference/limits)
