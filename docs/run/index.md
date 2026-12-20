---
title: Run queries
description: Execute scripts with F5 or Ctrl+Enter, watch rows stream in, cancel with Esc, read several result sets, messages and errors, and know SQL Studio's timeouts and limits.
---

# Run queries

This page explains what happens between pressing **F5** and seeing results: what runs, how rows arrive, how to stop a query, where messages and errors go, and which limits apply.

**What you'll learn**

- The ways to run a script, and why the first query on a new connection waits for you.
- How SQL Studio streams rows and limits simple `SELECT *` queries.
- How to cancel, and what cancelling can't undo.
- How result sets, messages and errors are shown.
- The timeouts and size limits.

## Execute a script

| How | Notes |
| --- | --- |
| **F5** | Runs the selection, or the whole script when nothing is selected. |
| **Ctrl+Enter** | Same as **F5**. |
| **Execute** in the toolbar | Same as **F5**. Gray while the connection is busy or closed. |
| **Query → Execute** | Same as **F5**. |

SQL Studio passes your statements to the connected engine. What is accepted depends on the engine, its version and your permissions:

- On SQL Server and Azure SQL, write T-SQL: queries, DML, DDL, stored procedures, transactions, permissions and administrative commands. A `GO` line separates batches. See [Batches with GO](/editor/#batches-with-go).
- On the local sample, write SQLite. The whole script goes to SQLite in one piece.

::: info The first query waits for you
When you connect to a server, the new tab holds `SELECT @@SERVERNAME AS ServerName, DB_NAME() AS DatabaseName;`. It doesn't run until you press **F5**, so you can check the server and database first. Reconnecting at startup never replays a script either. Only the local sample runs its own sales query automatically.
:::

### Before the script runs

Depending on the connection and your settings, SQL Studio does a few things first:

1. It checks every `GO` line. An invalid one stops the run with **Invalid GO on line N**.
2. When the script uses `@variables` that it never declares, it asks for a type and a value for each and sends them as parameters. See [Query parameters](/run/parameters).
3. On a connection tagged **Production**, it checks whether the script only reads. If it can't prove that, it asks before running. See [The Production guard](/run/production).
4. With **Query → Save query history** on, it records the script in the [query history](/run/history).
5. With **Query → Include actual plan** or **I/O and time statistics** on for the tab, it wraps the run in the matching `SET` statements. See [Execution plans](/performance/plans) and [I/O and time statistics](/performance/statistics).

## Watch the results arrive

SQL Studio shows the first rows of the first result set while the rest of the query runs. The grid fills in after about 16 rows or 150 milliseconds, whichever comes first. Meanwhile:

- The status bar says **Loading remaining rows…**.
- The row counter ends with an ellipsis, such as **16 rows…**.
- The **Execute** button is gray and the cancel button is red.

When the query finishes, the status bar shows **Query executed successfully**, the time in milliseconds and the row count of the current result set.

### Limit simple SELECT *

**Query → Limit simple SELECT \*** is on by default. With it on, a standalone SQL Server query of exactly this shape:

```sql
SELECT * FROM Sales.Orders;
```

is sent as `SELECT TOP (1001) * FROM Sales.Orders;`. The grid shows at most 1,000 rows anyway, and the extra row tells SQL Studio whether there were more. When there were, **Messages** says **Simple SELECT limited by SQL Studio. See Query → Limit simple SELECT \*.**

Only the plainest statement qualifies: one `SELECT * FROM` a one-, two- or three-part name, with nothing else in the script, not even a comment. These run exactly as typed:

```sql
SELECT * FROM Sales.Orders WHERE Status = N'Open';  -- has a filter
SELECT TOP (50) * FROM Sales.Orders;                 -- already bounded
SELECT o.* FROM Sales.Orders AS o;                   -- not SELECT *
```

Turn the option off when the exact statement matters, for example to measure how long the full scan takes. Expensive views can still take time to return their first row. The option doesn't apply to the local sample.

## Cancel a query

| How | Effect |
| --- | --- |
| **Esc** | Requests cancellation. The status bar shows **Cancelling…**, then **Query cancelled**. |
| The cancel button (red square) in the toolbar or Object Explorer | Same as **Esc**. |
| **Query → Cancel execution** | Same as **Esc**. |
| **Esc** again while the cancellation is pending | Closes the session. Use it when the server doesn't respond to the cancel. |

After closing the session, double-click the connection to reconnect. The server rolls back any transaction that was open on the closed session.

::: warning Cancelling can't undo committed work
Cancelling stops the current statement. Changes that were already committed, by an earlier statement or an earlier batch, stay committed. Inside an explicit transaction, the transaction can stay open after a cancel. SQL Studio reads `@@TRANCOUNT` after the cancel and shows the badge if it is; see [Transactions](/run/transactions).
:::

**Esc** only cancels when nothing else wants it: it first closes an open menu or dialog, the suggestion list, a focused find bar and the result filter.

## Several result sets

Each statement that returns rows produces a result set. When a run returns more than one, the results pane shows arrows and a counter such as **1/3** next to the tabs. Click the arrows to move between them.

```sql
SELECT TOP (5) name, create_date FROM sys.databases ORDER BY create_date DESC;
SELECT COUNT(*) AS Tables FROM sys.tables;
EXEC sp_who;
```

![The results pane showing the second of three result sets, with the counter and the arrows that move between them](/screenshots/en/results-sets.png)

Each result set keeps its own scroll position, sort and filter until the next run. See [Work with results](/run/results).

## Messages and errors

When a run returns no rows, as with an `UPDATE`, SQL Studio opens the **Messages** tab. When a run returns rows, the grid opens; choose **Messages** to read the rest.

**Messages** collects, in order:

- Informational messages from SQL Server, such as the output of `PRINT` and `RAISERROR` with a low severity.
- Notes from SQL Studio, such as **Result limit reached.**, **Long values were shortened in result 2.** or the **Limit simple SELECT \*** note.
- The error, if the run failed.
- A final status line, such as **Query completed · 15 rows affected** or **Query executed successfully**.

```sql
PRINT 'Starting cleanup';
UPDATE dbo.Notes SET Body = LTRIM(Body) WHERE Body LIKE ' %';
PRINT 'Done';
```

The copy button at the right of **Messages** copies all of it.

![The Messages tab after an UPDATE inside a transaction, with the PRINT output and the status line at the end](/screenshots/en/messages.png)

### When a statement fails

- The status bar turns red and shows **Operation failed**.
- **Messages** opens with the error. A SQL Server error starts with `SQL Server`, the error number and, when known, the line, followed by the server's message.
- When SQL Studio can map the error to a line of your script, **Messages** offers **Go to line**. See [Go to line from a SQL Server error](/editor/find-replace#go-to-line-from-a-sql-server-error).
- **Explain with assistant** opens the AI chat with the error and the SQL that ran attached. Nothing is sent until you press **Send**. See [Explain an error](/ai/explain-error).
- SQL Studio doesn't send the batches after the failing one. Result sets that arrived before the error stay available under **Results**.

## One operation per connection

Each connection has one session. Its tabs share the active database, temporary tables and transaction state, and only one operation runs on it at a time:

- While a query runs, **Execute** is gray and pressing **F5** on another tab of the same connection does nothing.
- Other connections are independent: you can run a query on another server at the same time.
- Clicking another table in Object Explorer cancels an automatic preview that is still running, but never a script you started.
- Background column lookups for [autocompletion](/editor/autocomplete) make way for your script.

After each run on SQL Server, SQL Studio reads `@@TRANCOUNT` on the same session and shows a badge while a transaction is open. See [Transactions](/run/transactions).

## Timeouts and limits

| What | Limit |
| --- | --- |
| Each batch on SQL Server, and each repetition of `GO n` | 60 seconds |
| Each statement on the SQLite sample | No limit. Press **Esc** to stop it. |
| Each batch of an estimated plan | 60 seconds |
| Commit or roll back from the transaction badge | 60 seconds |
| Connecting with Windows or SQL Server authentication | 15 seconds |
| Connecting with Microsoft Entra ID or Azure SQL | 120 seconds |
| Creating a database | 180 seconds |
| Result sets per run | 32 |
| Rows per result set | 1,000 |
| Columns per result set | 256 |
| Text loaded per run | About four million characters, shared by all result sets |
| One text cell | 8,192 UTF-16 code units, then shortened with `…` |
| One binary cell | 4,096 bytes, shown as hexadecimal, then shortened |
| Messages per run | 250, each up to 4,096 characters |

When a limit cuts a result, **Messages** says so and the row counter shows **(limit)**. To read more rows, page through the data in SQL:

```sql
DECLARE @Page int = 2, @PageSize int = 1000;

SELECT Id, OrderDate, Status
FROM Sales.Orders
ORDER BY Id
OFFSET (@Page - 1) * @PageSize ROWS
FETCH NEXT @PageSize ROWS ONLY;
```

## Troubleshooting

| Symptom | What to do |
| --- | --- |
| **No SQL to execute** | The editor or the selection is empty. |
| **Connect to a server to continue.** | The connection is closed. Double-click it in Object Explorer. |
| A timeout after 60 seconds | Make the query cheaper, or split the work into smaller batches. |
| **Execute** stays gray | Another operation is running on this connection. Wait, or press **Esc**. |
| Only 1,000 rows of a large table | The grid loads at most 1,000 rows per set. Filter or page in SQL. |

## Next steps

- [Work with results](/run/results)
- [Query parameters](/run/parameters)
- [Transactions](/run/transactions)
- [The Production guard](/run/production)
- [Query history](/run/history)
