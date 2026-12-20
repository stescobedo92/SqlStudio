---
title: Limits
description: Every size, row, time and count limit in SQL Studio, from the 4 MiB editor and the 60-second command timeout to result sets, JSON, histories, execution plans and AI agent tasks.
---

# Limits

SQL Studio bounds everything it reads, keeps or sends, so a huge result, plan or file can never freeze the window or exhaust memory. This page collects every limit with its value. When a limit is reached, SQL Studio says so: look for **(limit)** in the status bar, a note in **Messages** or a message in the status bar.

## Editor and files

| What | Limit | When it is reached |
| --- | --- | --- |
| Text in one editor tab | 4 MiB | Typing, pasting, **Replace all** or **Format SQL** that would exceed it is refused with **Files are limited to 4 MiB.** |
| File opened with **Open SQL file…** | 4 MiB, UTF-8 | **The file exceeds 4 MiB.** |
| SQL file opened from the Git panel | 4 MiB | **SQL file exceeds 4 MiB.** |
| A field of the connect dialog | One line, 4,096 bytes | **Use a single line up to 4096 bytes.** |
| **Find** and **Replace** fields | One line, 4,096 bytes | Further input is ignored. |
| **Filter loaded rows** | 4,096 bytes | Further input is ignored. |
| Query history search | 1,024 bytes | Further input is ignored. |
| Database name in **New Database** | 128 characters, no control characters | **Use up to 128 characters.** |

## Timeouts

| Operation | Timeout |
| --- | --- |
| Each batch of an editor run, preview or report on SQL Server | 60 seconds |
| A script, preview or report on the SQLite sample | None: SQLite's command timeout only bounds waiting for a lock, which the sample's single in-memory connection never does. Press **Esc** to stop a long statement. |
| Each batch of an estimated plan | 60 seconds |
| **Commit** or **Roll back** from the **Open transaction** badge | 60 seconds |
| Turning `SHOWPLAN_XML`, `STATISTICS XML` or `STATISTICS IO, TIME` on | 15 seconds |
| Turning them off again | 5 seconds. If that fails, SQL Studio closes the session instead of leaving it in that mode. |
| Reading `@@TRANCOUNT` after a run | 5 seconds |
| A refresh of the Live Activity Monitor: its sessions, or its permission check | 10 seconds |
| A refresh of the Live Activity Monitor's top queries | 30 seconds |
| **Kill session…**: the check of the session, then `KILL` | 10 seconds, then 30 seconds |
| `CREATE DATABASE` from **New Database** | 180 seconds |
| Opening a connection with Windows or SQL Server authentication | 15 seconds |
| Opening a connection with Microsoft Entra ID or Azure SQL | 120 seconds, to leave time for sign-in and MFA |
| A Git command | 180 seconds |
| A request to Ollama or an API provider | 120 seconds |
| An AI database task | 10 minutes in total |

A command that times out fails with the driver's message in **Messages**. For longer work, split the script or page through the data in SQL.

## Results

| What | Limit |
| --- | --- |
| Result sets per run | 32. Later sets are skipped with **Result limit reached.** in **Messages**. |
| Rows per result set | 1,000. The status bar shows **(limit)**. |
| Columns per result set | 256 |
| Characters across all result sets of one run | About 4,000,000. Each cell counts its length plus 16. |
| Text in one cell | 8,192 UTF-16 code units, then `…` |
| Binary value in one cell | 4,096 bytes, shown as `0x` and 8,192 hexadecimal digits, then `…` |
| Messages per run | 250, each up to 4,096 characters |
| First rows shown while a query runs | After 16 rows or 150 ms, whichever comes first |
| **Limit simple SELECT \*** | A standalone SQL Server `SELECT * FROM schema.object` of up to 1,024 characters fetches at most 1,001 rows: 1,000 plus one to detect truncation |
| Table or view preview | 20, 100 or 1,000 rows (**Query → Preview …**). 100 by default. |
| JSON view and **Copy JSON** | 32 MiB of JSON. Larger: **This JSON exceeds 32 MiB. Select fewer rows.** |

When a cell is shortened, **Messages** says **Long values were shortened in result N.** and the set is marked as truncated. Sorting, filtering, totals, **Copy** and **CSV** work on the loaded rows only.

::: tip Need more rows?
**Query → Export all rows…** (**Ctrl+Shift+E**) writes every row of every result set to a CSV, Excel or JSON file. See [Export all rows](#export-all-rows). To work with the rows in SQL Studio itself, page through them in SQL, for example with `ORDER BY … OFFSET … ROWS FETCH NEXT … ROWS ONLY`, or aggregate on the server.
:::

## Export all rows

| What | Limit |
| --- | --- |
| Rows, result sets and columns written | None: every row of every result set and every column |
| A value written | Whole, without the grid's 8,192-character limit |
| Rows and sets shown in the grid during an export | The usual limits above |
| Rows per Excel sheet | 1,048,576 with the column names. A larger set continues on another sheet. |
| Text in one Excel cell | 32,767 characters, then cut. **Messages** counts the cut values. |
| Digits of a number stored as an Excel number | 15 significant digits. Longer values are stored as text. |
| Excel sheet name | 31 characters |
| Progress updates | About four per second |

A file is complete only when the whole run succeeds. See [Export all rows](/run/export).

## Query history

| What | Limit |
| --- | --- |
| Entries | 500 |
| Text across all entries | 4 MiB |
| One script | 256 KiB. A longer script keeps its beginning and `-- [SQL Studio history: script truncated]`: it can be copied but not reopened. |
| Server and database name in an entry | 1,024 bytes each |
| Error kept in an entry | Its first line, up to 512 bytes |
| Archive file | 28 MiB |

The oldest entries expire first. See [Query history](/run/history).

## Query parameters

| What | Limit |
| --- | --- |
| Parameters per run | 100 |
| One value | One line, 64 KiB |
| `nvarchar(n)` | `n` from 1 to 4,000 UTF-16 code units, or `max` |
| `varchar(n)` | `n` from 1 to 8,000 characters, or `max` |
| `decimal(p,s)` | Precision from 1 to 38, scale from 0 to the precision |
| Type field | 40 bytes |
| Rows shown at once | Up to 8. Scroll for more. |

See [Query parameters](/run/parameters).

## Chat history

| What | Limit |
| --- | --- |
| Conversations | 50 |
| Text across all conversations | 8 MiB |
| Exchanges per conversation | 100 |
| Text per conversation | 1 MiB |
| Archive file | 56 MiB |

The oldest conversations expire first. See [Files and storage](/reference/files).

## Execution plans

| What | Limit |
| --- | --- |
| Plans per run | 256. Then **Only the first 256 plans are shown.** |
| One plan | 8 MiB of XML. A larger one shows **plan too large to show (over 8 MiB, or 32 MiB in all)**. |
| All plans of one run | 32 MiB of XML |
| Statements per plan | 2,000 |
| Operators per plan | 20,000. Beyond either count, the plan row says **only the first statements and operators**. |
| Missing indexes, conversions and parameters per statement | 64 of each |
| Statement text | 4,000 characters kept from the plan. The **Plan** tab shows the first 300 on one line, and the **Explain** summary the first 2,000. |
| Object, index and operator names | 512 characters |
| Misestimate warning | Estimated and actual rows differ by a factor of 10 or more |
| Plan summary sent with **Explain** | 16 KiB, marked when it is cut |
| Baselines for **Compare with baseline** | One at a time, in memory only, without its XML |

## Live Activity Monitor

| What | Limit |
| --- | --- |
| Refresh interval | 2, 5 or 10 seconds. 5 by default. |
| Sessions per refresh | 500 |
| SQL text per session or query | The first 65,536 characters |
| Top queries | 50, over the last 24 hours |
| Session ids **Kill session…** accepts | 51 to 32,767, never SQL Studio's own session or a system session |

See [Live Activity Monitor](/explore/activity-monitor).

## Ask AI to edit

| What | Limit |
| --- | --- |
| SQL sent | 32 KiB. A larger selection: **Select up to 32 KiB of SQL for Ask AI.** |
| Schema sent | 16 KiB and 20 tables or views, cut at a whole table with a note |
| Instruction | One line, 2 KiB |
| Reply read | 128,000 characters |
| Proposed SQL | 64 KiB, the first fenced `sql` block |
| Diff aligned line by line | 2,000 × 2,000 changed lines. Beyond that, the review shows every old line removed and every new line added. |

See [Ask AI to edit](/editor/ask-ai).

## AI assistant

| What | Limit |
| --- | --- |
| Model calls per task | 12, one of them reserved for the final answer when the task reaches its limit |
| Read attempts per Agent task | 8 |
| Time per task | 10 minutes |
| Retries of a response the provider cut short | 2 |
| Result preview shared with the provider | 5 rows and 6 columns per result, values over 96 characters shortened, only when you choose to share |
| Recent exchanges sent with a new question | 5, within about 96,000 characters |
| Message you send | 96,000 bytes |
| SQL attached with **Attach current tab** or **Attach selection** | 32 KiB |
| Error attached with **Explain with assistant** | 8 KiB of error and 16 KiB of SQL, each marked when it is cut |
| **Send preview** follow-up | 32 KiB of question, SQL and preview |
| Model ID in **Settings** | 128 bytes, no spaces |

Each model call, including retries, can count against your plan or API quota. See [Agent mode](/ai/agent).

## T-SQL analysis

| What | Limit |
| --- | --- |
| Script analyzed while you type | 4 MiB. A larger script isn't analyzed. |
| Findings per script | 500 |
| Delay after the last edit | About 600 ms |

See [T-SQL analysis](/editor/analysis).

## Editing rows in the grid

| What | Limit |
| --- | --- |
| Rows you can edit | The rows loaded, at most 1,000 per result set |
| Changes per **Apply** | 5,000 |
| Text you type in one cell | 1 MiB, one line |
| Each statement of an apply on SQL Server | 30 seconds |
| Reading the table's metadata | 15 seconds |
| A cell that can't be edited | Values shortened when they loaded: over 8,192 characters or 4,096 bytes |

See [Edit data in the grid](/run/edit-data).

## Autocompletion

| What | Limit |
| --- | --- |
| Columns read for one object | 4,096 |
| Suggestions in the list | 200, eight visible at a time |
| Script read around the caret to find `FROM` and `JOIN` sources | 256 KiB before and after |

Column lookups run only while the connection is idle and are cached per connection, database and object.

## Snippets

| What | Limit |
| --- | --- |
| Your snippets | 200 |
| SQL in one snippet | 64 KiB. Larger: **A snippet holds 1 byte to 64 KiB of SQL.** |
| Title | 80 characters, one line |
| Prefix | 1 to 32 letters, digits or underscores |
| Placeholders that **Tab** visits | 64 per snippet |
| `snippets.json` | 32 MiB |

See [Snippets](/editor/snippets).

## Command palette

| What | Limit |
| --- | --- |
| Items in the list | The 200 best matches, ten visible at a time |
| Search text | One line, 256 bytes |
| Query history entries offered | The 50 newest that can be opened |
| Recently chosen items that move up | 8, for this session only |

See [Command palette](/editor/palette).

## Charts

| What | Limit |
| --- | --- |
| Rows a chart reads | The loaded rows the **Results** view shows: at most 1,000 per result set. A chart never queries again. |
| Y columns | 8 for bars, lines and areas. 3 for scatter. 1 for pie. |
| Pie slices | 8. More: the smallest are summed into **Other**, with a warning. |
| Categories drawn | About one per 3 pixels of width. The rest: **First N of M**. |
| Exact sums and averages | 38 digits. Larger totals are left out and named above the chart. |
| Markers on a line | Every point up to 30 points; past that, only the point shown |

See [Chart results](/run/charts).

## Schema compare

| What | Limit |
| --- | --- |
| Objects per side | About 5,000 tables, views, functions, procedures and triggers |
| Module definitions per side | 32 MB of text |
| Each catalog query | 120 seconds |
| Sides read at a time | One: the source, then the target, each holding only its own connection |
| Sync script | 4 MiB, the editor's limit |

See [Compare schemas](/explore/schema-compare).

## Connections

| What | Limit |
| --- | --- |
| Operations per connection | One at a time |
| Sessions opened in the background at startup | 3 at a time, and only one Microsoft sign-in at a time |

## Git

| What | Limit |
| --- | --- |
| Output of one Git command | 4 MiB |
| Clone and remote URLs | HTTPS only, without user name, password, query or fragment |

## Next steps

- [Files and storage](/reference/files) explains where the histories live.
- [FAQ](/reference/faq) covers what to do when you hit a timeout or a row limit.
