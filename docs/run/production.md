---
title: The Production guard
description: How SQL Studio checks scripts on Production connections, the exact rules for what counts as read-only, the confirmation dialog, what the guard covers and why it is not a security boundary.
---

# The Production guard

On a connection tagged **Production**, SQL Studio reads every script before it runs. If it can prove that the script only reads, the script runs at once. Otherwise a confirmation names the server and database, and only **Run on Production** runs it.

**What you'll learn**

- When the guard runs and how it decides.
- The exact rules for what counts as read-only.
- Which scripts run at once and which ask, with examples.
- What the guard covers, what it doesn't, and why it is not a permission boundary.

::: info Prerequisite
Tag the connection as **Production** first. See [Environments](/connect/environments). Untagged, Development and Test connections, and the local sample, never ask.
:::

## How the check works

When you press **F5** or **Ctrl+Enter**, or choose **Execute**, on a Production connection:

1. SQL Studio splits the selection or script into batches at `GO` lines.
2. A separate parser process reads each batch with Microsoft's T-SQL parser, with quoted identifiers on. The parser has no database connection, and nothing is sent to the server.
3. If every statement in every batch is on the read-only list below, the script runs at once.
4. Otherwise, including when a batch has a syntax error or the parser can't start, SQL Studio shows the confirmation.

The check is deliberately strict: it says read-only only when it can prove it. When in doubt, it asks.

When the script uses `@variables` that it never declares, the [parameters dialog](/run/parameters) comes first and the check second. The check reads only the SQL text, so a parameter never makes a script read-only, and the confirmed run gets exactly the values you gave.

## What counts as read-only

A script runs without asking only when **every** statement is one of these:

| Statement | Examples |
| --- | --- |
| `SELECT` without `INTO`, including common table expressions and `UNION` | `SELECT * FROM dbo.Orders;` · `WITH c AS (SELECT 1 AS n) SELECT n FROM c;` |
| `DECLARE` of variables or table variables | `DECLARE @n int = 5;` · `DECLARE @t TABLE (id int);` |
| Assignment to a variable | `SET @n = @n + 1;` · `SET @n += 1;` |
| `PRINT` | `PRINT @n;` |
| An ON/OFF session option, except the four below | `SET NOCOUNT ON;` |
| `SET STATISTICS …` | `SET STATISTICS IO ON;` |
| `SET TRANSACTION ISOLATION LEVEL …` | `SET TRANSACTION ISOLATION LEVEL READ UNCOMMITTED;` |

These ON/OFF options always ask, because they start transactions or change later writes: `IMPLICIT_TRANSACTIONS`, `ANSI_DEFAULTS`, `REMOTE_PROC_TRANSACTIONS` and `DISABLE_DEF_CNST_CHK`.

Even an allowed statement asks when it contains, anywhere inside it:

| Inside the statement | Why |
| --- | --- |
| `SELECT … INTO` | Creates and fills a table. |
| `OPENROWSET`, including `OPENROWSET(BULK …)` | Reaches a remote or bulk source. |
| `OPENQUERY` or `OPENDATASOURCE` | Reaches a remote source. |
| A linked server, as in `linked.db.dbo.t` | Reaches another server. |
| `NEXT VALUE FOR` | Advances a sequence, which is a change. |
| `EXEC` or `EXECUTE` | Runs code that the check can't see. |
| A `SELECT` over the `OUTPUT` of an `INSERT`, `UPDATE`, `DELETE` or `MERGE` | Composable DML changes data. |

A batch larger than 4 MiB, or one that contains a NUL character, also asks. An empty script, or one with only comments, runs at once.

## Examples

### Runs at once

```sql
SELECT TOP (100) OrderId, Status, Total
FROM Sales.Orders
ORDER BY OrderId DESC;
```

```sql
WITH Recent AS (
    SELECT CustomerId, COUNT(*) AS Orders
    FROM Sales.Orders
    WHERE OrderDate >= DATEADD(day, -30, SYSDATETIME())
    GROUP BY CustomerId
)
SELECT c.Name, r.Orders
FROM Recent AS r
JOIN Sales.Customers AS c ON c.Id = r.CustomerId;
```

```sql
SET NOCOUNT ON;
DECLARE @n int = (SELECT COUNT(*) FROM Sales.Orders);
SET @n += 1;
PRINT @n;
```

```sql
DECLARE @t TABLE (id int);
SELECT id FROM @t;
SET STATISTICS IO ON;
```

```sql
SET TRANSACTION ISOLATION LEVEL READ UNCOMMITTED;
SELECT * FROM Sales.Orders WITH (NOLOCK);
```

### Asks first

| Script | Reason |
| --- | --- |
| `UPDATE Sales.Orders SET Status = N'Shipped' WHERE OrderId = 7;` | Writes data. |
| `DELETE FROM Sales.Orders;` · `TRUNCATE TABLE Sales.Orders;` · `MERGE …` | Write data. |
| `SELECT 1; DROP TABLE dbo.t;` | One statement in the script is not a read. |
| `SELECT 1 AS n INTO #t;` | `SELECT … INTO` creates a table. |
| `INSERT INTO @t SELECT 1;` | An insert, even into a table variable. |
| `EXEC dbo.ReportSales;` | A procedure could do anything. |
| `BEGIN TRAN;` | Starts a transaction. |
| `SET IMPLICIT_TRANSACTIONS ON;` · `SET ANSI_DEFAULTS ON;` | Options that start transactions. |
| `SET CONTEXT_INFO 0x01;` | Not an ON/OFF option on the list. |
| `IF 1 = 1 SELECT 1;` | Control flow is not on the list, even around a `SELECT`. |
| `DECLARE c CURSOR FOR SELECT 1;` | A cursor is not a variable declaration. |
| `USE master;` | Changes the session's database. |
| `WAITFOR DELAY '00:00:01';` | Not on the list. |
| `SELECT NEXT VALUE FOR dbo.OrderNumbers;` | Advances a sequence. |
| `SELECT * FROM OPENQUERY(linked, 'SELECT 1');` | Remote source. |
| `SELECT * FROM linked.db.dbo.t;` | Linked server. |
| `SELEC 1;` | Syntax error: the check can't prove anything. |

::: tip Run only the reads
In a script that mixes reads and writes, select just the `SELECT` statements and press **F5**. The guard checks only the selection, so a selected read runs at once.
:::

## The confirmation

![The Run on Production? dialog with the PRODUCTION badge, the server and database, and the Cancel and Run on Production buttons](/screenshots/en/production-confirm.png)

The dialog **Run on Production?** shows:

- The **PRODUCTION** badge with the server and database the script would run on.
- **SQL Studio could not confirm that this script only reads.**
- **Check the server and database before you run it.**
- **Cancel** and, in red, **Run on Production**.

| Key or button | Effect |
| --- | --- |
| **Run on Production** | Runs the script. |
| **Cancel** or **Esc** | Closes the dialog. Nothing runs. |
| **Enter** | Does nothing, so a reflex keypress never runs the script. |

When you confirm, SQL Studio runs exactly the batches it checked, never the editor's current text, so edits you make after pressing **F5** don't slip into the run. A confirmed run is recorded in the [query history](/run/history) like any other run; a cancelled one is not.

## UPDATE or DELETE without WHERE

A second check runs before every editor run on a SQL Server or Azure SQL connection, **whatever its environment tag**. It protects data on Development and Test connections too.

When you press **F5** or **Ctrl+Enter**, or choose **Execute**, the [T-SQL analysis](/editor/analysis) worker reads exactly the batches about to run, the selection or the whole script. The worker only parses and has no database connection. If a batch holds an `UPDATE` or `DELETE` without `WHERE` (rule [SQL001](/editor/analysis#sql001-update-or-delete-without-where)), SQL Studio asks **Run without WHERE?** before anything runs:

![The Run without WHERE? dialog naming the connection, then each statement with its line, such as This DELETE has no WHERE and changes every row of [#Customers], with Cancel and Run anyway](/screenshots/en/no-where-confirm.png)

- Each statement appears with its line: **Line 3 · This DELETE has no WHERE and changes every row of [#Customers].** Up to three are listed, then **+N more**.
- **Run anyway** continues. **Cancel** and **Esc** stop, and nothing runs. **Enter** does nothing.

When the analysis can't read the script, it can't prove that no such statement is there, so it asks **Run without a check?** with the reason: a batch with a syntax error, or a worker that didn't start or answer.

What counts as filtered follows the rule: a `WHERE` clause, `WHERE CURRENT OF`, `TOP (n)`, a table variable, a common table expression or an inner join in `FROM`. See [SQL001](/editor/analysis#sql001-update-or-delete-without-where) for examples. An `UPDATE` or `DELETE` inside the body of `CREATE PROCEDURE`, `CREATE FUNCTION` or `CREATE TRIGGER` doesn't ask, because creating the module changes no rows; the editor still marks it. Turning SQL001 off in the **Problems** panel hides its markers but never turns this check off.

### One flow with the Production guard

Both checks look at the same batches, in this order:

1. SQL Studio splits the selection or script into batches at `GO` lines.
2. The no-`WHERE` check reads them. If it finds nothing, or you choose **Run anyway**, the same batches continue.
3. On a **Production** connection, the guard classifies those batches and asks **Run on Production?** unless they only read. An `UPDATE` or `DELETE` never only reads, so on Production such a script asks both questions: first about the missing `WHERE`, then about Production.
4. The run executes exactly the batches both checks saw, never the editor's text at the time you answer.

Each check applies whenever the run would start, including when it interrupts an autocompletion lookup and starts right after it. The SQLite sample has neither check: its scripts use SQLite syntax and its in-memory data is recreated on every connect.

## What the guard covers

| Covered | Not covered, and why |
| --- | --- |
| **F5**, **Ctrl+Enter**, **Execute** and **Query → Execute** | **Display estimated plan** (Ctrl+L): the server compiles the script without running it. |
| Runs with **Include actual plan** or **I/O and time statistics** on | Object Explorer previews and reports: SQL Studio generates fixed read-only queries. |
| A run that starts while an autocompletion lookup is in progress | **Commit** and **Roll back** in the transaction badge: they are explicit choices in their own dialog. |
| **Refresh** after editing rows in the grid: it reruns the query through both checks | |
| **Apply** of [grid changes](/run/edit-data): it always asks **Apply changes on Production?**, because grid changes always write | |
| | Opening a query history entry or a generated script: inserting text never runs it. |
| | The AI chat: it has its own review before any SQL runs. See [AI assistant](/ai/). |

## A guard, not a security boundary

::: danger
The Production guard protects your own work from mistakes. It is not a permission boundary and it doesn't make a connection read-only.
:::

- It doesn't change what the server allows. If your login can write, a confirmed script writes, and other tools can write without asking.
- A read can still cost a lot: a large scan or a query with locking hints can load the server or block other sessions.
- A read can still return sensitive data.
- Tags live in your local profile. Another computer, or a profile without the tag, doesn't ask.

For real protection, connect with a login that has only the permissions you need, for example a read-only user for investigation work, and keep the **Production** tag as a second line of defense.

## Troubleshooting

| Question | Answer |
| --- | --- |
| Why did a plain `SELECT` ask? | Look for another statement in the script, a syntax error, `SELECT … INTO`, `EXEC`, a linked server or `OPENQUERY`. Syntax from another dialect, such as `LIMIT`, is a syntax error in T-SQL. |
| Why did `IF EXISTS (…) SELECT …` ask? | Control flow is not on the read-only list. Run the `SELECT` on its own. |
| Can I turn the guard off for one connection? | Change its tag with **Right-click → Environment**. The guard applies to **Production** only. |
| Does the estimated plan ask? | No. It compiles the script without running it. See [Execution plans](/performance/plans). |

## Next steps

- [Environments](/connect/environments)
- [Transactions](/run/transactions)
- Tutorial: [Work safely on Production](/tutorials/production)
