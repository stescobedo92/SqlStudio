---
title: T-SQL analysis
description: As you type, SQL Studio parses your T-SQL on a worker without a database connection and marks UPDATE or DELETE without WHERE, comparisons with NULL, non-sargable predicates, NOLOCK and more, with a Problems panel, per-rule switches and a check before risky scripts run.
---

# T-SQL analysis

As you type, SQL Studio reads your T-SQL and marks statements that are likely mistakes or that keep SQL Server from using an index. It only parses: nothing is sent to the server and nothing runs.

**What you'll learn**

- When the analysis runs, where, and what it never does.
- How the line markers, the **Problems** panel and the status bar show findings.
- Every rule, with what it flags, what it leaves alone and why.
- How to turn rules off.
- How the analysis stops a script with an `UPDATE` or `DELETE` without `WHERE` before it runs.

## How it works

1. About 600 ms after you stop typing, SQL Studio splits the tab's script into batches at `GO` lines, exactly as a run does.
2. It sends the batches to an analysis worker: a separate driver process that parses them with Microsoft's T-SQL parser (`TSql170Parser`). The worker has **no database connection**, so nothing reaches the server and nothing runs.
3. The findings come back with their line inside each batch, and SQL Studio places them on the editor's lines.

The analysis covers the whole script of the tab, also when part of it is selected. It works on SQL Server and Azure SQL connections, and in a tab whose connection is closed. It does not run:

- On the **Local sample (SQLite)**: its scripts use SQLite syntax, which the T-SQL parser can't read.
- On a script larger than 4 MiB.

The worker is separate from the parser that [Format SQL](/editor/formatting) and the [Production guard](/run/production) use, so typing never delays either of them.

## See the findings

![The editor with a red, amber or blue bar beside each line that has a finding, a colored line under each statement or expression, and 8 problems in the status bar](/screenshots/en/analysis-markers.png)

| Where | What it shows |
| --- | --- |
| Line numbers | A bar in red (error), amber (warning) or blue (information) beside each line with a finding. Rest the pointer on it to read the finding in the status bar; click it to place the cursor there. |
| Under the code | A line under the statement or expression the finding is about, in the same color. |
| Status bar | A badge such as **8 problems**, colored like the most serious finding. Click it to open **Problems**. |
| **Problems** tab | Every finding of the tab, in script order. |

Markers follow the text you analyzed. While you type, they stay where they were until the next analysis, about 600 ms after you stop.

### The Problems panel

Open it with **View → Problems**, **Ctrl+Shift+M** or the **Problems** tab beside **Results**, **JSON**, **Messages** and **Plan**. Press **Ctrl+Shift+M** again to return to the results.

![The Problems panel with the rule switches SQL001 to SQL008 at the top, then one row per finding with its severity, rule, message and line](/screenshots/en/problems-panel.png)

| Column | Content |
| --- | --- |
| **Severity** | **Error**, **Warning** or **Info**. |
| **Rule** | The rule's id, such as `SQL003`. |
| **Message** | What the statement does and how to fix it. |
| **Line** | The editor line. Click the row to put the cursor on that line and column. |

When there is nothing to show, the panel says why: **No problems found in this tab.**, **Analyzing…**, that the sample isn't analyzed, or that scripts over 4 MiB aren't analyzed.

## Rules

| Rule | Severity | Finds |
| --- | --- | --- |
| [SQL000](#sql000-syntax-error) | Error | A batch that doesn't parse |
| [SQL001](#sql001-update-or-delete-without-where) | Error | `UPDATE` or `DELETE` without `WHERE` |
| [SQL002](#sql002-comparison-with-null) | Warning | `= NULL`, `<> NULL`, `!= NULL` |
| [SQL003](#sql003-function-or-arithmetic-on-a-column) | Warning | A function or arithmetic on a column in `WHERE` or `ON` |
| [SQL004](#sql004-nolock-or-readuncommitted) | Warning | `NOLOCK` or `READUNCOMMITTED` table hints |
| [SQL005](#sql005-select-in-saved-code) | Info | `SELECT *` in a view, procedure, function or `INSERT … SELECT` |
| [SQL006](#sql006-table-without-schema) | Info | A table or view name without its schema |
| [SQL007](#sql007-like-with-a-leading) | Info | `LIKE` with a pattern that starts with `%` |
| [SQL008](#sql008-deprecated-feature) | Warning | `TEXT`, `NTEXT`, `IMAGE`, and `SET ROWCOUNT` before DML |

Each rule reports only what the parse tree proves. Where a rule can't be precise about a construct, it says nothing rather than guess, so the examples below list what each rule leaves alone as carefully as what it flags.

### SQL000 Syntax error

A batch that the parser can't read is one problem, at the parser's first error, with its message: **Syntax error: Incorrect syntax near 'SELEC'.** The other batches are still analyzed. A batch with a NUL character, and an invalid `GO` line such as `GO 0`, are reported the same way. This rule can't be turned off.

### SQL001 UPDATE or DELETE without WHERE

**This DELETE has no WHERE and changes every row of [dbo].[Orders].**

| Flags | Leaves alone |
| --- | --- |
| `UPDATE dbo.Orders SET Status = 'Shipped';` | `UPDATE dbo.Orders SET Status = 'Shipped' WHERE Id = 7;` |
| `DELETE FROM #work;` | `DELETE dbo.Orders WHERE CURRENT OF orders_cursor;` |
| `UPDATE o SET Status = 1 FROM Sales.Orders AS o;`, named as `[Sales].[Orders]` | `DELETE TOP (100) FROM dbo.Log;`: `TOP` limits the rows |
| | `DELETE FROM @rows;`: a table variable lives only in its batch |
| | `WITH old AS (SELECT * FROM dbo.Log WHERE d < @cut) DELETE FROM old;`: the expression filters |
| | `UPDATE o SET … FROM dbo.Orders AS o JOIN dbo.Lines AS l ON l.OrderId = o.Id;`: the inner join filters |
| | `TRUNCATE TABLE dbo.Log;` and `MERGE` |

**Why:** a statement without `WHERE` changes every row, and it is rarely meant to. Before such a script runs on a SQL Server connection, SQL Studio [asks first](/run/production#update-or-delete-without-where). A statement inside the body of a procedure, function or trigger is marked too, but it runs only when the module runs: creating the module doesn't ask.

### SQL002 Comparison with NULL

**A comparison with NULL is never true. Use IS NULL.**

| Flags | Leaves alone |
| --- | --- |
| `WHERE City = NULL` | `WHERE City IS NULL` |
| `WHERE NULL <> City`, which suggests `IS NOT NULL` | `UPDATE dbo.t SET City = NULL WHERE …`: an assignment |
| `CASE WHEN City != NULL THEN 1 END` | `WHERE City > NULL` |

**Why:** with the default `ANSI_NULLS ON`, a comparison with `NULL` is unknown, never true, so the filter returns no rows and the condition is never met.

### SQL003 Function or arithmetic on a column

**YEAR(o.OrderDate) prevents an index seek on the column. Compare the bare column instead.**

The rule reads the comparisons, `BETWEEN` and `IN` lists of `WHERE` and `ON`. It flags a side that applies a function, `CAST`, `CONVERT`, `COALESCE`, `ISNULL`, `IIF`, `NULLIF` or arithmetic (`+ - * / %`) to a column, when the other side holds only constants, variables or parameters.

| Flags | Leaves alone |
| --- | --- |
| `WHERE YEAR(OrderDate) = 2026` | `WHERE OrderDate >= '2026-01-01' AND OrderDate < '2027-01-01'` |
| `WHERE Total + 1 = @limit` | `WHERE OrderDate >= DATEADD(day, -7, @today)`: the column is bare |
| `WHERE ISNULL(Discount, 0) BETWEEN 1 AND 5` | `WHERE CAST(OrderDate AS date) = @day`: SQL Server can still seek |
| `WHERE LEFT(Code, 2) IN ('MX', 'PE')` | `ON a.Id + 1 = b.Id`: both sides have columns |
| `ON u.Id = t.Id AND UPPER(u.Code) = 'A'` | `WHERE YEAR(d) = (SELECT MAX(y) FROM dbo.Years)`: a subquery |
| | `SELECT YEAR(OrderDate) …` and `HAVING SUM(Total) > 1` |

**Why:** an index stores the column's values, not the function's results. SQL Server must compute the expression for every row and scan instead of seeking.

### SQL004 NOLOCK or READUNCOMMITTED

**NOLOCK reads uncommitted data: rows can repeat, go missing or roll back.**

| Flags | Leaves alone |
| --- | --- |
| `FROM dbo.Orders WITH (NOLOCK)` | `FROM dbo.Orders WITH (UPDLOCK, ROWLOCK)` |
| `JOIN dbo.Lines WITH (READUNCOMMITTED)` | |

**Why:** a dirty read can see a row twice or not at all while pages split, and can return changes that later roll back. Consider `READ COMMITTED SNAPSHOT` or `SNAPSHOT` isolation instead.

### SQL005 SELECT * in saved code

**SELECT \* in a view, procedure or function changes with the table. List the columns.**

| Flags | Leaves alone |
| --- | --- |
| `CREATE VIEW dbo.v AS SELECT * FROM dbo.Orders` | `SELECT * FROM dbo.Orders`: an ad hoc query |
| `CREATE PROCEDURE dbo.p AS SELECT o.* FROM dbo.Orders AS o` | `… WHERE EXISTS (SELECT * FROM dbo.Lines …)`: only asks whether a row exists |
| `INSERT INTO dbo.Archive SELECT * FROM dbo.Orders` | `SELECT COUNT(*) …` |

**Why:** a view keeps the column list it had when it was created, and an `INSERT … SELECT *` fails or shifts values when either table gains a column.

### SQL006 Table without schema

**[Orders] has no schema. Write it as schema.name, such as dbo.**

| Flags | Leaves alone |
| --- | --- |
| `SELECT Id FROM Orders` | `SELECT Id FROM dbo.Orders` |
| `CREATE TABLE Orders (…)`, `DROP VIEW v`, `TRUNCATE TABLE w`, `CREATE INDEX … ON Orders (…)` | Temporary tables (`#work`), table variables and common table expressions |
| `UPDATE o SET … FROM Orders AS o …`, for `Orders` | The alias `o` itself, and `inserted` and `deleted` in a trigger |

**Why:** a name without schema resolves through each user's default schema, so the same script can reach a different table for another login, and SQL Server spends time resolving it.

### SQL007 LIKE with a leading %

**LIKE '%son' starts with a wildcard, so it reads every row.**

| Flags | Leaves alone |
| --- | --- |
| `WHERE Name LIKE '%son'` | `WHERE Name LIKE 'son%'` |
| `WHERE t.Name NOT LIKE N'%a%'` | `WHERE Name LIKE @pattern`: the pattern is unknown |

**Why:** an index can seek a known prefix. A pattern that starts with `%` has none, so SQL Server reads every row. For word searches, consider full-text search.

### SQL008 Deprecated feature

**TEXT is deprecated. Use varchar(max), nvarchar(max) or varbinary(max).**

| Flags | Leaves alone |
| --- | --- |
| `text`, `ntext` and `image` in a table, variable, parameter or `CAST` | `nvarchar(max)` and `varbinary(max)` |
| `SET ROWCOUNT 500;` followed by `DELETE`, `UPDATE`, `INSERT` or `MERGE` in the batch | `SET ROWCOUNT 500;` before a `SELECT`, and `SET ROWCOUNT 0` before the DML |

**Why:** these types and `SET ROWCOUNT` on data changes are deprecated and will be removed from SQL Server. Use the `(max)` types and `TOP`.

## Turn rules on and off

The top of the **Problems** panel has a switch for each rule from `SQL001` to `SQL008`. Click one to turn it off: its findings leave the list, the markers and the count. Click it again to turn it back on. The status bar names the rule and why it matters when the pointer rests on its switch.

SQL Studio saves your choice in `settings.json`, as `"disabled_rules": ["SQL006"]`. Syntax errors always show.

::: warning The run check ignores the switches
Turning `SQL001` off hides its markers, but a script with an `UPDATE` or `DELETE` without `WHERE` still asks before it runs. See [the run check](/run/production#update-or-delete-without-where).
:::

## Limits

| What | Limit |
| --- | --- |
| Script analyzed while you type | 4 MiB |
| Findings per script | 500 |
| Delay after the last edit | About 600 ms |

The analysis reads the text in front of it. It doesn't follow procedures you call, read the definition of a view, run dynamic SQL in `EXEC (…)` or `sp_executesql`, or know your tables, so it can't tell whether a column is indexed. Columns count characters as the T-SQL parser does: a character outside the Basic Multilingual Plane, such as an emoji, counts as two.

## Next steps

- [Production guard and the no-WHERE check](/run/production)
- [Format SQL](/editor/formatting)
- [Keyboard shortcuts](/reference/shortcuts)
