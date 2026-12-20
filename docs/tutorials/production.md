---
title: Work safely on Production
description: An intermediate tutorial. Tag a connection as Production, see a read-only SELECT run at once and an UPDATE ask Run on Production, then follow a preview, transaction, @@ROWCOUNT check and commit workflow.
---

# Work safely on Production

<Badge type="warning" text="Intermediate" /> · 20 minutes

SQL Studio lets you tag a saved connection as **Development**, **Test** or **Production**. On a Production connection, every script you run from the editor is checked first: if SQL Studio cannot prove that it only reads, it asks before sending it. In this tutorial you tag a practice connection as Production, watch the guard work, and follow a workflow that makes a data change safe to review and easy to undo.

| | |
| --- | --- |
| **You need** | The LocalDB connection and the `SqlStudioPractice` tables from [Connect to LocalDB](/tutorials/localdb). Tutorial [Batches and transactions](/tutorials/batches-transactions) helps but is not required. |
| **You will have** | A habit for changing data on an important server: preview, change inside a transaction, check the row count, then commit or roll back. |
| **Engine** | SQL Server. The SQLite sample has no environment tag. |

::: warning Practice on a practice connection
You tag your **LocalDB** connection as Production only to see the guard. Do not try this tutorial's `UPDATE` on a real production server. Set the tag back to **None** at the end.
:::

## Step 1: Tag the connection

1. In Object Explorer, right-click the `(localdb)\MSSQLLocalDB` server row.
2. Choose **Environment**, then **Production**. The current tag has a check mark.

![The Environment submenu with None, Development, Test and Production](/screenshots/en/environment-menu.png)

The connect dialog offers the same choice in its **Environment** row, so you can tag a connection when you create it. The tag is saved with the profile in `connections.json` on this computer. See [Environment tags](/connect/environments).

**You should see** the tag in three places:

- a red **PRODUCTION** badge at the left of the status bar,
- a red **PRODUCTION** label at the end of the server row in Object Explorer,
- a red line under every tab of that connection.

![The red PRODUCTION badge in the status bar and on the server row](/screenshots/en/production-badge.png)

| Tag | Color | Extra confirmation |
| --- | --- | --- |
| **None** | No badge | No |
| **Development** | Green | No |
| **Test** | Amber | No |
| **Production** | Red | Yes, for any script that is not provably read-only |

## Step 2: A read-only SELECT runs at once

Choose `SqlStudioPractice` in the database selector, open a new tab and run:

```sql
SELECT OrderId, CustomerId, Status
FROM dbo.Orders
WHERE Status = N'Pending'
ORDER BY OrderId;
```

**You should see** 15 pending orders, from `1026` to `1082`, with no question asked.

Before the run, SQL Studio parsed the script with SQL Server's T-SQL parser in a separate worker process that has no database connection. Nothing was sent to the server until the parser confirmed that every statement only reads.

## Step 3: An UPDATE asks first

Now run a change:

```sql
UPDATE dbo.Orders
SET Status = N'Cancelled'
WHERE OrderId = 1082;
```

**You should see** a dialog titled **Run on Production?** It shows the **PRODUCTION** badge, the target as `server · database`, and two lines: **SQL Studio could not confirm that this script only reads.** and **Check the server and database before you run it.**

![The Run on Production confirmation with Cancel and Run on Production](/screenshots/en/production-confirm.png)

Only the red **Run on Production** button runs the script. **Esc** closes the dialog without running anything, and **Enter** never confirms it. Click **Cancel** for now: nothing was sent to the server.

::: info Exactly what you checked runs
When you confirm, SQL Studio runs the batches it checked, never the editor's current text. If you edit the script while the dialog is open, your edit is not what runs.
:::

## Step 4: Know what counts as read-only

A script runs at once only when **every** statement in **every** batch is one of these:

| Runs at once | Examples |
| --- | --- |
| A `SELECT` without `INTO`, including `WITH … SELECT` | `SELECT * FROM dbo.Orders WITH (NOLOCK);` |
| `DECLARE`, including table variables | `DECLARE @n int = (SELECT COUNT(*) FROM dbo.Orders);` |
| A variable assignment | `SET @n += 1;` |
| `PRINT` | `PRINT @n;` |
| `SET STATISTICS …` | `SET STATISTICS IO ON;` |
| `SET TRANSACTION ISOLATION LEVEL …` | `SET TRANSACTION ISOLATION LEVEL READ UNCOMMITTED;` |
| An ON/OFF session option | `SET NOCOUNT ON;` |

Anything else asks, including:

| Asks before running | Why |
| --- | --- |
| `INSERT`, `UPDATE`, `DELETE`, `MERGE`, `TRUNCATE TABLE` | They change data, also on a table variable. |
| `SELECT … INTO` | It creates a table. |
| `CREATE`, `ALTER`, `DROP` | They change the schema. |
| `EXEC` of any procedure | SQL Studio cannot see what the procedure does, even if it only reads. |
| `BEGIN TRANSACTION`, `COMMIT`, `ROLLBACK` | They change the transaction state. |
| `IF`, `WHILE`, cursors, `USE`, `WAITFOR` | They are not plain reads. |
| `OPENROWSET`, `OPENQUERY`, `OPENDATASOURCE`, a linked server name, `NEXT VALUE FOR` | They reach beyond a local read or change a sequence. |
| `SET IMPLICIT_TRANSACTIONS`, `ANSI_DEFAULTS`, `REMOTE_PROC_TRANSACTIONS`, `DISABLE_DEF_CNST_CHK` | They start transactions or change later writes. |
| A syntax error | A script that does not parse cannot be proven read-only. |

::: tip Mixed scripts
One write anywhere in the script is enough to ask. If you only want to run the `SELECT` at the top of a long script, select it and press **F5**: only the selection is checked and run.
:::

## Step 5: Preview the rows you will change

The safe workflow has four parts: preview, change inside a transaction, check, then commit or roll back. Start with a `SELECT` that uses exactly the `WHERE` clause of your change:

```sql
SELECT OrderId, CustomerId, Status
FROM dbo.Orders
WHERE OrderId = 1082
  AND Status = N'Pending';
```

**You should see** exactly one row. If the preview returns more rows than you expect, stop and fix the condition before you write the `UPDATE`.

## Step 6: Change inside a transaction and check @@ROWCOUNT

Run the change, wrapped in a transaction, with the same condition:

```sql
BEGIN TRANSACTION;

UPDATE dbo.Orders
SET Status = N'Cancelled'
WHERE OrderId = 1082
  AND Status = N'Pending';

SELECT @@ROWCOUNT AS RowsChanged;
```

The guard asks: check the target in the dialog and click **Run on Production**.

**You should see**:

- `RowsChanged` `1` in the grid, read immediately after the `UPDATE`;
- the **Open transaction** badge next to **PRODUCTION** in the status bar.

The change exists only inside your session until you commit. Other sessions that need those rows wait for your transaction to end, so do not leave it open longer than necessary.

## Step 7: Look at the result before you commit

While the transaction is open, check the data. A `SELECT` runs at once:

```sql
SELECT OrderId, Status
FROM dbo.Orders
WHERE OrderId = 1082;
```

**You should see** `Cancelled`. Your own session sees its uncommitted change.

## Step 8: Commit or roll back

Click the **Open transaction** badge. In **End the open transaction?**:

- choose **Commit** if `RowsChanged` was what you expected; SQL Studio runs `WHILE @@TRANCOUNT > 0 COMMIT`;
- choose **Roll back** otherwise; SQL Studio runs `IF @@TRANCOUNT > 0 ROLLBACK` and the row is `Pending` again.

The dialog itself is the confirmation, so the badge's buttons do not ask again. If you type `COMMIT;` in the editor instead, the guard asks, because `COMMIT` is not a read.

**You should see** **Transaction committed** or **Transaction rolled back** in the status bar, and the badge disappears.

::: tip Make errors end the transaction
Add `SET XACT_ABORT ON;` at the top of the script. Then a run-time error in the `UPDATE` rolls the whole transaction back instead of leaving it open.
:::

## Step 9: Understand what the guard is not

The Production guard protects **your own work** from a slip of the keyboard. It is not a permission system.

- **It only exists in SQL Studio.** Other tools, scripts and colleagues connect to the same server without it.
- **The tag is a local label.** It lives in your `connections.json`. Someone else's profile for the same server has its own tag, or none.
- **It decides by parsing, not by permissions.** It asks whenever it cannot prove a script only reads, so some harmless scripts ask too, such as `EXEC` of a reporting procedure.
- **Read-only is not harmless.** A `SELECT` can still scan a huge table, hold shared locks or return sensitive data. It runs at once.
- **Other paths have their own rules.** An estimated plan (**Ctrl+L**) needs no confirmation because SQL Server compiles it without executing anything. SQL that the AI chat runs goes through its own review, **Allow this query?**, and agent reads are limited to verified `SELECT` statements.

Real protection comes from the server: use a login with only the permissions you need, such as read-only access for reporting, and separate accounts for changes.

## Step 10: Remove the practice tag

Right-click the LocalDB server, choose **Environment**, then **None** (or **Development**). The red badge and lines disappear.

## Common mistakes

| Symptom | Cause and fix |
| --- | --- |
| A plain `SELECT` asked for confirmation | Something else in the script is not a read: a `GO`-separated batch further down, an `IF`, an `EXEC`, or a syntax error. Select just the `SELECT` to run it alone. |
| No **Environment** item in the context menu | You right-clicked a database or object, or the connection is the sample. Right-click the server row. |
| Pressing **Enter** did not run the script | By design. Click **Run on Production**. |
| The badge says **Open transactions (2)** | The script opened a second level. Commit or roll back with the badge to end all levels. |
| The tag disappeared after deleting and re-adding the connection | The tag belongs to the saved profile. Choose it again in the connect dialog. |

## Next steps

- [Production guard](/run/production) is the reference for the classification rules.
- [Environment tags](/connect/environments) covers tagging in the connect dialog.
- [Security and privacy](/security) explains what SQL Studio stores and sends.
