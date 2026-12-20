---
title: Transactions
description: See when a transaction is left open, commit or roll it back from the status bar badge, and how SQL Studio asks before Disconnect, Delete connection and Exit. Includes worked examples with BEGIN TRAN, nested transactions and savepoints.
---

# Transactions

A transaction left open holds locks, can block other users and disappears with its changes if the session ends. SQL Studio watches for it: after every run on SQL Server it reads `@@TRANCOUNT` on the same session, shows a badge while a transaction is open and asks before anything would end that session.

**What you'll learn**

- How the **Open transaction** badge works.
- How to commit or roll back from the badge, and what SQL Studio runs when you do.
- Which actions ask first: **Disconnect**, **Delete connection…** and **Exit**.
- How nested transactions and savepoints show up, through worked examples.

## How SQL Studio tracks transactions

After each run on SQL Server, including a run you cancelled, SQL Studio sends this fixed query in its own command on the same session:

```sql
SELECT @@TRANCOUNT
```

`@@TRANCOUNT` is the transaction nesting level of the session: `BEGIN TRAN` adds one, `COMMIT` subtracts one and `ROLLBACK` sets it to zero. If the value can't be read, SQL Studio keeps the last known state. The local SQLite sample always reports no open transaction.

Because all tabs of a connection share one session, a transaction opened in one tab is open in every tab of that connection.

## The Open transaction badge

While `@@TRANCOUNT` is above zero:

- The status bar shows **Open transaction**, or **Open transactions (2)** when transactions are nested.
- The server's row in Object Explorer shows a lock.

![The status bar with the Open transaction badge next to the status text](/screenshots/en/open-transaction.png)

Click the badge to decide what to do. The dialog **End the open transaction?** names the server and database, says **Commit keeps the changes. Roll back discards them.** and **The session stays open either way.**

![The End the open transaction dialog with the badge, the server and database, and the Cancel, Roll back and Commit buttons](/screenshots/en/transaction-dialog.png)

| Button | SQL Studio runs | Result |
| --- | --- | --- |
| **Commit** | `WHILE @@TRANCOUNT > 0 COMMIT;` | Commits every nesting level. The status bar says **Transaction committed**. |
| **Roll back** | `IF @@TRANCOUNT > 0 ROLLBACK;` | Rolls back the whole transaction. The status bar says **Transaction rolled back**. |
| **Cancel** | Nothing | The transaction stays open. |

These are fixed statements, sent only when you press the button, with a 60-second timeout. While a query is running on the connection, the dialog says **Wait for the running query to finish.** and the buttons are disabled.

## Actions that ask first

SQL Studio never ends a session that has an open transaction without asking.

| Action | Dialog | After you choose |
| --- | --- | --- |
| **Disconnect** | **Disconnect with an open transaction?** | **Commit** or **Roll back**, then **Then SQL Studio closes the session.** |
| **Delete connection…** | **Delete with an open transaction?** | **Commit** or **Roll back**, then **Then you can confirm the deletion.** |
| **Exit** | **Roll back open transactions?** · **1 connection has an open transaction.** · **SQL Studio discards their uncommitted changes and exits.** | **Roll back and exit** rolls back every idle session with an open transaction, then quits. A session that is still running a query ends when SQL Studio quits, and the server rolls it back. **Cancel** keeps SQL Studio open. |

If you connect again with the same server, database and login while a transaction is open on that connection, SQL Studio keeps the existing session and opens the transaction dialog instead of replacing it.

::: danger Closing a stuck session
Pressing **Esc** twice closes a session that doesn't respond to a cancel. The server then rolls back whatever was open. Commit first if you want to keep the changes and the session still responds.
:::

## Worked examples

These examples use the `dbo.Notes` table from the [LocalDB example](/connect/#example-localdb). Run each script with **F5** and watch the status bar.

### 1. Review before committing

```sql
BEGIN TRAN;

UPDATE dbo.Notes
SET Body = UPPER(Body)
WHERE Id = 1;

SELECT Id, Body FROM dbo.Notes WHERE Id = 1;
```

The grid shows the changed row and the status bar shows **Open transaction**. Other sessions that try to read that row may wait for your transaction. Check the result, then click the badge and choose **Commit** or **Roll back**. You can also type the statement yourself in any tab of the same connection:

```sql
ROLLBACK;
```

The badge disappears after the run.

### 2. Nested transactions

SQL Server doesn't have independent inner transactions. An inner `COMMIT` only lowers the count; a `ROLLBACK` without a savepoint name undoes everything up to the outermost `BEGIN TRAN`.

```sql
BEGIN TRAN;                                        -- @@TRANCOUNT = 1
INSERT INTO dbo.Notes (Body) VALUES (N'Outer');

BEGIN TRAN;                                        -- @@TRANCOUNT = 2
INSERT INTO dbo.Notes (Body) VALUES (N'Inner');

SELECT @@TRANCOUNT AS Level;
```

`Level` is 2 and the badge reads **Open transactions (2)**. Now run:

```sql
COMMIT;
SELECT @@TRANCOUNT AS Level;
```

`Level` is 1 and the badge reads **Open transaction**. Nothing is permanent yet: the inner commit only decremented the count. Finally:

```sql
ROLLBACK;
SELECT COUNT(*) AS Notes FROM dbo.Notes WHERE Body IN (N'Outer', N'Inner');
```

`Notes` is 0: the rollback undid both inserts, including the one whose inner transaction was "committed". The badge is gone.

::: tip The badge's Commit handles nesting
**Commit** in the badge dialog runs `COMMIT` until `@@TRANCOUNT` reaches zero, so one click makes every level permanent.
:::

### 3. Savepoints

A savepoint lets you undo part of a transaction without ending it:

```sql
BEGIN TRAN;
INSERT INTO dbo.Notes (Body) VALUES (N'Keep me');

SAVE TRANSACTION BeforeCleanup;
DELETE FROM dbo.Notes WHERE Body <> N'Keep me';

ROLLBACK TRANSACTION BeforeCleanup;   -- undoes only the DELETE

SELECT @@TRANCOUNT AS Level, COUNT(*) AS Notes FROM dbo.Notes;
```

Rolling back to a savepoint doesn't change `@@TRANCOUNT`, so `Level` is still 1 and the badge stays. Commit from the badge to keep the inserted row.

### 4. Implicit transactions

With `IMPLICIT_TRANSACTIONS` on, statements such as `INSERT`, `UPDATE` and `DELETE` start a transaction without `BEGIN TRAN`. The badge makes that visible:

```sql
SET IMPLICIT_TRANSACTIONS ON;
UPDATE dbo.Notes SET Body = Body WHERE Id = 1;
SELECT @@TRANCOUNT AS Level;
```

`Level` is 1 and **Open transaction** appears, although the script never said `BEGIN TRAN`. `SET ANSI_DEFAULTS ON` turns implicit transactions on as well. Turn the option off again with `SET IMPLICIT_TRANSACTIONS OFF;` after you commit or roll back.

### 5. All or nothing with TRY…CATCH

For changes that must succeed together, let the script decide:

```sql
SET XACT_ABORT ON;

BEGIN TRY
    BEGIN TRAN;
    INSERT INTO dbo.Notes (Body) VALUES (N'Step 1');
    INSERT INTO dbo.Notes (Body) VALUES (NULL);   -- fails: Body is NOT NULL
    COMMIT;
END TRY
BEGIN CATCH
    IF @@TRANCOUNT > 0 ROLLBACK;
    THROW;
END CATCH;
```

The second insert fails, the `CATCH` block rolls back the first one and `THROW` reports the error in **Messages**. No badge remains.

## On a Production connection

`BEGIN TRAN`, `COMMIT` and `ROLLBACK` typed in a script are not read-only statements, so on a connection tagged **Production** the script asks for confirmation before it runs. The badge's **Commit** and **Roll back** buttons don't go through that check: they are explicit choices you make in their own dialog. See [The Production guard](/run/production).

## Next steps

- [The Production guard](/run/production)
- [Run queries](/run/)
- Tutorial: [Batches and transactions](/tutorials/batches-transactions)
