---
title: Batches and transactions
description: An intermediate tutorial on SQL Server. Split a script with GO and GO 3, use temporary tables shared by every tab of a connection, then open, nest, roll back and commit transactions with the Open transaction badge.
---

# Batches and transactions

<Badge type="warning" text="Intermediate" /> · 30 minutes

You run a script made of several batches, repeat one with `GO 3`, keep data in a temporary table that every tab of the connection can see, and then work with transactions: open one, watch the **Open transaction** badge, nest a second level, roll back, commit, and see what SQL Studio asks before a disconnect or exit.

| | |
| --- | --- |
| **You need** | A connection to a **test** SQL Server, such as the LocalDB connection from [Connect to LocalDB](/tutorials/localdb). |
| **You will have** | A clear picture of how SQL Studio sends batches, what a session keeps between runs, and how to end a transaction safely. |
| **Engine** | SQL Server. On the SQLite sample, `GO` is not a separator and the badge never appears. |

Everything in this tutorial uses a `#Events` temporary table, so it leaves nothing behind when you disconnect.

## Background: one session per connection

Each connection in Object Explorer owns exactly one database session, in its own driver process.

- All tabs of a connection share that session: the active database, temporary tables, `SET` options and the open transaction.
- Only one operation runs per connection at a time. A second connection gives you a second, independent session.
- **Esc** asks the server to cancel the running batch. Pressing **Esc** again while the cancellation is pending closes the session.

## Step 1: Write a script with GO and GO 3

Open a new tab on the LocalDB connection (**Ctrl+N**) and paste:

```sql
-- Batch 1: a temporary table for this session
CREATE TABLE #Events (
    Id        int IDENTITY(1,1) PRIMARY KEY,
    Label     nvarchar(40) NOT NULL,
    CreatedAt datetime2(0) NOT NULL DEFAULT SYSDATETIME()
);
GO
-- Batch 2: runs three times
INSERT INTO #Events (Label) VALUES (N'tick');
GO 3
-- Batch 3: a variable lives only in its own batch
DECLARE @count int = (SELECT COUNT(*) FROM #Events);
PRINT CONCAT(N'Events so far: ', @count);
SELECT Id, Label FROM #Events ORDER BY Id;
```

![A script split into batches by GO lines](/screenshots/en/editor-batches.png)

A standalone `GO` line ends a batch. SQL Studio splits the script itself and sends each batch to the server separately, in order. `GO 3` sends the batch before it three times. The editor ignores `GO` inside strings, quoted identifiers and comments.

## Step 2: Run it and read the results

Press **F5**.

**You should see** a grid with three rows, `1 tick`, `2 tick` and `3 tick`. Switch to the **Messages** tab: it shows the `PRINT` output.

```text
Events so far: 3
Query executed successfully
```

![The Messages tab with server messages and the run status](/screenshots/en/messages.png)

::: info Results and messages
Every statement that returns rows adds a result set, up to 32 per run. `PRINT` output and informational messages from the server go to **Messages**. When a run fails, SQL Studio switches to **Messages** to show the error.
:::

## Step 3: See where a batch ends

Variables do not survive `GO`. Run this in the same tab:

```sql
SELECT 1 AS first;
GO
SELECT @count;
GO
SELECT 3 AS third;
```

**You should see** in **Messages**:

```text
SQL Server · 137 ·  line 3
Must declare the scalar variable "@count".
Operation failed
```

with a **Go to line 3** button. The first batch ran and its result is still in **Results**, but the third batch did not run: when a batch fails, SQL Studio stops and sends nothing after it.

::: warning Common mistake: GO with extra text
`GO` must be alone on its line, optionally followed by a positive number such as `GO 3` and a comment. `GO;` or `GO 0` stop the run before anything is sent, with **Invalid GO on line N. Use GO or GO followed by a positive integer.**
:::

## Step 4: Share a temporary table between tabs

Open a second tab on the **same** connection and run:

```sql
SELECT COUNT(*) AS EventsVisibleHere FROM #Events;
```

**You should see** `3`. Both tabs share one session, so they share its temporary tables. A tab on a different connection would fail with `Invalid object name '#Events'.`

## Step 5: Open a transaction

Back in the first tab, run:

```sql
BEGIN TRANSACTION;
INSERT INTO #Events (Label) VALUES (N'pending change');
SELECT COUNT(*) AS EventsInsideTransaction FROM #Events;
```

**You should see** `4` in the grid and an orange **Open transaction** badge in the status bar. The server row in Object Explorer gets a lock icon.

![The Open transaction badge in the status bar](/screenshots/en/open-transaction.png)

After every run on SQL Server, SQL Studio reads `@@TRANCOUNT` on the same session with a separate, fixed query. The badge follows that count. It belongs to the connection, so every tab of the connection shows it.

## Step 6: Nest a second level

Run:

```sql
BEGIN TRANSACTION;
INSERT INTO #Events (Label) VALUES (N'nested');
SELECT @@TRANCOUNT AS Depth;
```

**You should see** `Depth` `2` and the badge now reads **Open transactions (2)**.

::: info Nested transactions in SQL Server
A nested `BEGIN TRANSACTION` only increases `@@TRANCOUNT`. An inner `COMMIT` decreases it by one and makes nothing permanent. Only the outermost `COMMIT` keeps the work, and a `ROLLBACK` at any level undoes everything back to the first `BEGIN TRANSACTION`.
:::

## Step 7: An error does not end the transaction

Run a statement that fails:

```sql
INSERT INTO #Events (Label) VALUES (NULL);
```

**You should see** error 515, `Cannot insert the value NULL into column 'Label'…`, in **Messages**, and the badge still reads **Open transactions (2)**. Whether an error ends a transaction depends on the error and on `SET XACT_ABORT`. SQL Studio does not guess: it shows what `@@TRANCOUNT` reports after the run.

## Step 8: Roll back with the badge

Click the badge. A dialog asks **End the open transaction?** It names the server and database and shows the badge again.

![The End the open transaction dialog with Cancel, Roll back and Commit](/screenshots/en/transaction-dialog.png)

| Button | What SQL Studio runs | Result |
| --- | --- | --- |
| **Cancel** | Nothing | The transaction stays open. |
| **Roll back** | `IF @@TRANCOUNT > 0 ROLLBACK` | Every level is undone. |
| **Commit** | `WHILE @@TRANCOUNT > 0 COMMIT` | Every level is committed. |

The session stays open either way. Click **Roll back**.

**You should see** **Transaction rolled back** in the status bar and the badge disappears. Run `SELECT COUNT(*) FROM #Events;`: the count is `3` again, because both inserts were undone. The temporary table itself was created before the transaction, so it is still there.

## Step 9: Commit a nested transaction

Run this script. It ends with an inner `COMMIT`, so one level stays open:

```sql
BEGIN TRANSACTION;
INSERT INTO #Events (Label) VALUES (N'kept');
BEGIN TRANSACTION;
INSERT INTO #Events (Label) VALUES (N'kept too');
COMMIT;
```

**You should see** **Open transaction**: `@@TRANCOUNT` went from 2 back to 1. Click the badge and choose **Commit**. **You should see** **Transaction committed** and the badge disappears. `SELECT COUNT(*) FROM #Events;` now returns `5`.

::: tip Commit in your script instead
You can always end a transaction in SQL with `COMMIT` or `ROLLBACK`. The badge is a safety net for the case where a script leaves one open by mistake, for example after an error.
:::

## Step 10: Disconnect, delete or exit with an open transaction

Open a transaction again:

```sql
BEGIN TRANSACTION;
INSERT INTO #Events (Label) VALUES (N'before disconnect');
```

Now try to leave:

| You choose | SQL Studio asks | Your options |
| --- | --- | --- |
| **Disconnect** (right-click the server, or **Connection → Disconnect**) | **Disconnect with an open transaction?** | **Roll back** or **Commit**, then SQL Studio closes the session. **Cancel** keeps everything. |
| **Delete connection…** | **Delete with an open transaction?** | **Roll back** or **Commit**, then you confirm the deletion. |
| **File → Exit** or closing the window | **Roll back open transactions?** with the number of connections that have one | **Roll back and exit** discards their uncommitted changes and quits. **Cancel** stays. |

Choose **Disconnect**, then **Roll back**. The session closes, and with it the `#Events` table.

::: warning Closing a stuck session
If a batch hangs, press **Esc** once to request cancellation. Pressing **Esc** again while the cancellation is pending closes the session. The server then rolls back any open transaction on its own. Cancelling never undoes work that was already committed.
:::

## Common mistakes

| Symptom | Cause and fix |
| --- | --- |
| `Invalid object name '#Events'` in a new tab | The tab belongs to a different connection, or the session was closed by a disconnect. Temporary tables live as long as the session. |
| `Must declare the scalar variable` | The variable was declared in an earlier batch. Declare it after the last `GO` that precedes its use. |
| The badge stayed after `COMMIT` | The transaction was nested. Each `COMMIT` removes one level. Click the badge and choose **Commit** to end every level. |
| Other sessions wait on your tables | An open transaction holds its locks until it ends. Commit or roll back as soon as you have checked the result. |
| A long script stopped halfway | A batch failed. SQL Studio does not run the batches after a failing one. Fix it and run the rest by selecting it. |
| `GO` does nothing on the sample | The sample runs SQLite and receives the whole script at once. |

## Next steps

- [Transactions](/run/transactions) summarizes the badge and every confirmation.
- [Work safely on Production](/tutorials/production) combines a transaction with the Production guard.
- [Execute scripts](/run/) lists everything that happens when you press **F5**.
