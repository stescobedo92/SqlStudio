---
title: Work with results
description: Navigate the result grid, sort, filter and summarize loaded rows, copy and export CSV safely, and read results as JSON.
---

# Work with results

The results pane shows what a query returned. You can move through the grid, sort and filter the loaded rows, total a range of cells, copy them, export a CSV file or read them as JSON. None of this queries the server again.

**What you'll learn**

- How values appear in the grid and how to move through it.
- How sorting, filtering and the range summary work, and why they use loaded rows only.
- What **Copy**, **CSV** and **Ctrl+C** produce, including how they protect spreadsheets from formulas.
- How the JSON view represents types and its limits.

## The grid

Each result set appears as a grid. The `#` column numbers the rows in the order they arrived, and keeps those numbers when you sort or filter, so you can always tell where a row came from.

| Value | How it appears |
| --- | --- |
| `NULL` | The word `NULL` in gray on a shaded cell |
| Numbers | As the engine returned them, with a dot as the decimal separator. `decimal` and `numeric` keep every digit. |
| `bit` | `True` or `False` |
| `datetime`, `datetime2` | `2026-12-18 14:05:00.0000000` |
| `datetimeoffset` | ISO 8601, such as `2026-12-18T14:05:00.0000000-06:00` |
| Binary | Hexadecimal, such as `0x1F8B08` |
| A column without a name | `Column 1`, `Column 2` and so on |

Long values are shortened at 8,192 UTF-16 code units, or 4,096 bytes for binary, and end with `…`. **Messages** then says **Long values were shortened in result 1.**

### Move through the grid

| Action | How |
| --- | --- |
| Select a cell | Click it. The grid takes the keyboard. |
| Move | Arrow keys, **Page Up**, **Page Down** |
| Select a range | **Shift**+click, or **Shift** with the arrow keys |
| Scroll | Mouse wheel. **Shift** + wheel scrolls sideways. |
| Show more columns | The arrows near **Copy** when the columns don't fit |
| Next or previous result set | The arrows beside the **Results** tab |
| Back to the editor | Click the editor |

## Sort loaded rows

Click a column header to sort by that column. Click again to reverse the order and a third time to return to the loaded order. An arrow in the header shows the direction: **↑** ascending, **↓** descending.

![The grid sorted by Total in descending order, with the arrow in its header, and filtered by the text mon in the box above the grid](/screenshots/en/grid-sort-filter.png)

| Values | Order |
| --- | --- |
| Numbers | By value, including decimals, negatives and exponents: `-1.5`, `-1.25`, `0`, `9`, `10`, `1E+3` |
| Booleans | `False` before `True` |
| Text | Ignoring case |
| Dates | As text. Their `YYYY-MM-DD …` form sorts in date order. |
| `NULL` | Always last, in both directions |
| Equal values | Keep their loaded order, in both directions |

You sort by one column at a time. For a multi-column order, use `ORDER BY` in the query.

## Filter loaded rows

1. Click the **Filter loaded rows** box above the grid.
2. Type some text.

The grid keeps the rows that contain the text in any column, ignoring case. The counter beside the box shows how many match, such as **12 of 60 loaded rows**. When nothing matches, the grid says **No loaded rows match the filter.**

- `NULL` cells never match, not even when you type `null`.
- **Esc** clears the filter. **Enter**, **Tab** or **Down** moves from the box to the grid.
- Each result set keeps its own sort and filter until the next run.

On the local sample, run `SELECT * FROM Sales;` and type `monitor` in the filter: the grid keeps the 12 orders for monitors. Then click the **Total** header twice to see the largest first.

## Summarize a range

Select a range of cells with **Shift**+click or **Shift** and the arrow keys. The bar above the grid then summarizes it:

![A selected range of numeric cells with Count, Sum, Avg, Min and Max in the bar above the grid](/screenshots/en/grid-summary.png)

| Figure | Meaning |
| --- | --- |
| **Count** | Non-null cells in the range |
| **Sum** | Exact sum of the numeric cells |
| **Avg** | Exact average, with up to six more decimals than the values, rounded half away from zero |
| **Min** / **Max** | Smallest and largest numeric value, as written |

The figures are exact for decimals: SQL Studio adds the digits as written instead of converting them to floating point. A sum or average beyond 38 digits shows **—**. When no cell is selected, the bar reminds you: **Sort and filter use loaded rows only and never query again**.

## Loaded rows only

Sorting, filtering and totals work on the rows the grid already holds: at most 1,000 per result set, as the **(limit)** indicator shows. They never query the server again. If a result reached the limit, the sort, the filter and the totals describe the first 1,000 rows, not the whole table. For a complete answer, ask the server:

```sql
SELECT Status, COUNT(*) AS Orders, SUM(Total) AS Revenue
FROM Sales.Orders
GROUP BY Status;
```

## Copy and export

| Action | What you get |
| --- | --- |
| **Copy** above the grid, or **Query → Copy results** | The current result set as tab-separated text with a header row |
| **CSV** above the grid, or **Query → Export to CSV…** | A CSV file of the current result set, saved where you choose. The default name is `Results.csv`. |
| **Ctrl+C** on one cell | That cell's exact value |
| **Ctrl+C** on a range | The range as tab-separated text, with its column names |

The grid, **Copy**, **CSV** and **Ctrl+C** follow the current sort and filter: what you see is what you get. They contain the loaded rows only. To write every row a query returns, use [Export all rows](/run/export) (**Ctrl+Shift+E**).

Details of the formats:

- `NULL` is written as `NULL`.
- In tab-separated text, tabs and line breaks inside a value become spaces, so each row stays on one line.
- CSV quotes every field and doubles any quote inside it. Lines end with CRLF and the file is UTF-8 without a byte order mark.
- Copying a single cell with **Ctrl+C** keeps its exact value, line breaks included.

### Protection against spreadsheet formulas

A spreadsheet can treat a pasted or imported value that starts with `=`, `+`, `-` or `@` as a formula and evaluate it. **Copy**, **CSV** and **Ctrl+C** on a range put an apostrophe before such text, so the spreadsheet shows the value and never evaluates it. Spaces and quotes before the character don't hide it. Values that are plain numbers, such as `-32`, are left alone.

| Value in the grid | In CSV |
| --- | --- |
| `=HYPERLINK("https://example.com")` | `"'=HYPERLINK(""https://example.com"")"` |
| `@SUM(A1)` | `"'@SUM(A1)"` |
| `-32` | `"-32"` |
| `a,"b"` | `"a,""b"""` |
| `NULL` | `"NULL"` |

::: tip
The apostrophe is part of the exported text. If you load the CSV into another database rather than a spreadsheet, remove it there, or export the data with a query instead.
:::

## View results as JSON

Choose **JSON** beside **Results** to see the current result set as an array of objects. **Copy JSON**, or **Ctrl+C** (**⌘C** on a Mac) with the JSON pane focused, copies the whole array.

![The JSON view of a result set with the Copy JSON button](/screenshots/en/json-view.png)

On the local sample:

```sql
SELECT Id, Product, Price FROM Products WHERE Price > 2000;
```

```json
[
  {
    "Id": 2,
    "Product": "Monitor",
    "Price": 6899
  },
  {
    "Id": 4,
    "Product": "Camera",
    "Price": 2799
  }
]
```

How values become JSON:

| SQL value | JSON |
| --- | --- |
| Numbers | JSON numbers. `decimal` values keep their exact digits, such as `98765432109876543210.0100`. |
| `bit` | `true` or `false` |
| `NULL` | `null` |
| Text | JSON strings, with escapes |
| Dates and binary | Their display strings, such as `"2026-12-18 00:00:00.0000000"` and `"0x1F8B08"` |
| Repeated column names | A unique suffix: the second `Id` becomes `Id_2` |

Good to know:

- The JSON view shows the rows in their **loaded** order. It ignores the grid's sort and filter, as do **Send preview** and the assistant's results.
- Only the current result set is shown and copied. The result set arrows work in the JSON view too.
- Scroll with the wheel, the arrow keys, **Page Up**, **Page Down**, **Home** and **End**. Use **Shift** + wheel or **Left** and **Right** for long lines.
- A JSON view larger than 32 MiB is refused with **This JSON exceeds 32 MiB. Select fewer rows.**
- Check the row limit before exporting: the JSON holds at most the 1,000 loaded rows.

## Next steps

- [Run queries](/run/)
- [Transactions](/run/transactions)
- [Limits](/reference/limits)
