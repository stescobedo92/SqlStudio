---
title: Editing basics
description: Work with query tabs and files, move and select text, undo and redo, run a selection or the whole script, split T-SQL into GO batches and know the editor's limits.
---

# Editing basics

The editor is where you write SQL. It is built for scripts: it knows `GO` batches, runs only what you select and keeps up to 4 MiB of text per tab.

**What you'll learn**

- How tabs relate to connections and files.
- The keys for moving, selecting and undoing.
- How SQL Studio decides what to run.
- How `GO` and `GO n` split a T-SQL script into batches.

## Tabs and files

Each connection has its own tabs, and every tab of a connection uses the same session. See [The interface](/guide/interface#query-tabs) for the tab strip.

| Action | Shortcut | Notes |
| --- | --- | --- |
| New tab | **Ctrl+N** | Also **New query** in the toolbar or **+** after the last tab. |
| Open a script | **Ctrl+O** | Opens a UTF-8 file up to 4 MiB in a new tab. A UTF-8 byte order mark is removed. |
| Save | **Ctrl+S** | Always opens a save dialog, suggesting the tab's name. With a Git repository open, the dialog starts in the repository folder. |
| Close tab | **Ctrl+W** | Asks **Close query** before discarding unsaved changes. |
| Next tab | **Ctrl+Tab** | Cycles through the tabs of the selected connection. |

An asterisk after a tab name marks unsaved changes. SQL Studio stores line breaks as LF, so a file you open with CRLF line endings is saved with LF.

## Move and select

| Keys | Action |
| --- | --- |
| Arrow keys | Move the caret. |
| **Home** / **End** | Start or end of the line. |
| **Ctrl+Home** / **Ctrl+End** | Start or end of the script. |
| **Page Up** / **Page Down** | Move one screen up or down. |
| **Ctrl+Left** / **Ctrl+Right** | Move by word. |
| **Shift** with any of the above | Extend the selection. |
| **Ctrl+A** | Select the whole script. |
| Double-click | Select a word. |
| **Ctrl+Backspace** / **Ctrl+Delete** | Delete the previous or next word. |
| Mouse wheel / **Shift** + wheel | Scroll vertically or horizontally. |

For line editing shortcuts such as **Ctrl+/** and **Tab**, see [Formatting and line editing](/editor/formatting#line-editing-shortcuts).

## Undo and redo

| Keys | Action |
| --- | --- |
| **Ctrl+Z** | Undo. |
| **Ctrl+Y** or **Ctrl+Shift+Z** | Redo. |

The editor keeps up to 200 steps per tab. Some commands that change many places at once count as a single step, so one **Ctrl+Z** undoes all of it:

- **Replace all** in the [find bar](/editor/find-replace).
- **Format SQL**. See [Formatting](/editor/formatting).
- **Ctrl+/**, **Tab** and **Shift+Tab** on several lines.
- Accepting a suggestion from [autocompletion](/editor/autocomplete).

## Run the selection or the whole script

**F5**, **Ctrl+Enter**, the **Execute** button and **Query → Execute** all follow one rule:

- If text is selected, only the selection runs.
- Otherwise, the whole script runs.

Given this script, select line 3 alone and press **F5**:

```sql
SELECT COUNT(*) AS Orders FROM dbo.Orders;

SELECT TOP (5) * FROM dbo.Orders ORDER BY OrderDate DESC;

DELETE FROM dbo.Orders WHERE Status = 'Cancelled';
```

Only the `SELECT TOP (5)` query runs. The `DELETE` stays in the editor, untouched. This makes it practical to keep related statements in one tab and run them one at a time.

When a selected statement fails on SQL Server, the line in the error counts from the first line of the selection, and **Go to line** puts the caret on the right line of the full script. See [Go to line from an error](/editor/find-replace#go-to-line-from-a-sql-server-error).

::: tip Empty script
If the editor or the selection holds only spaces, the status bar shows **No SQL to execute** and nothing runs.
:::

## Batches with GO

On SQL Server, a line that holds only `GO` separates batches. SQL Studio splits the script there and sends each batch to the server in order, on the same session. `GO` is a client command: the server never sees it.

```sql
DROP VIEW IF EXISTS dbo.RecentOrders;
GO
CREATE VIEW dbo.RecentOrders AS
SELECT TOP (10) Id, OrderDate, Status
FROM dbo.Orders
ORDER BY OrderDate DESC;
GO
SELECT * FROM dbo.RecentOrders;
```

`CREATE VIEW` must be the first statement of its batch, which is why the script needs the `GO` lines.

![A T-SQL setup script in the editor that creates and fills temporary tables, split into batches by GO lines](/screenshots/en/editor-batches.png)

### Repeat a batch with GO n

`GO` followed by a positive whole number runs the previous batch that many times:

```sql
DROP TABLE IF EXISTS #Numbers;
CREATE TABLE #Numbers (n int IDENTITY(1, 1), Created datetime2 DEFAULT SYSDATETIME());
GO
INSERT INTO #Numbers DEFAULT VALUES;
GO 3
SELECT n, Created FROM #Numbers;
```

The last query returns three rows. The temporary table survives between batches because they all run on the same session.

### What counts as GO

| Line | Meaning |
| --- | --- |
| `GO` | End of batch. |
| `go` or `  GO` | Same. Case doesn't matter and leading spaces are allowed. |
| `GO 3` | Run the previous batch three times. |
| `GO 3 -- again` or `GO /* note */` | Comments after `GO` are allowed. |
| `GO;` | **Invalid.** |
| `GO 0`, `GO -2`, `GO 2 3`, `GO abc` | **Invalid.** |
| `GO` inside a string, a quoted identifier or a comment | Not a separator. It stays part of the SQL. |

An invalid `GO` stops the run before anything is sent and shows **Invalid GO on line 4. Use GO or GO followed by a positive integer.**, with the actual line number.

The same lexer that colors the editor decides whether a `GO` is inside a string or a comment, so this script is one batch:

```sql
SELECT 'Line one
GO
Line three' AS Message;
```

### Things to know about batches

- Variables live only in their batch. A `DECLARE` before a `GO` is gone after it.
- On SQL Server, each batch, and each repetition of `GO n`, may run for up to 60 seconds. The sample has no time limit: press **Esc** to stop a long statement.
- The [local sample](/guide/first-query) sends the whole script to SQLite in one piece and does not split it at `GO`. Use semicolons there.
- SQLCMD commands such as `:r` and `:setvar` are not supported.

## Syntax highlighting

The editor colors keywords, built-in functions, numbers, strings and comments, and shows line numbers in the gutter. Highlighting is purely visual. It never rejects or changes a statement, so syntax that the editor doesn't know still runs as typed. What the server accepts depends on the engine, its version and your permissions.

## Limits

| Limit | Value | What happens at the limit |
| --- | --- | --- |
| Text per tab | 4 MiB | Typing or pasting past the limit shows **Files are limited to 4 MiB.** Opening a larger file shows **The file exceeds 4 MiB.** |
| Undo history | 200 steps per tab | The oldest steps are dropped. |
| Time per batch on SQL Server | 60 seconds | The batch fails with a timeout error in **Messages**. |
| Time per statement on the sample | None | It runs until it finishes or you press **Esc**. |

**Replace all** and **Format SQL** also refuse a change that would take the script past 4 MiB. For all limits in one place, see [Limits](/reference/limits).

## Next steps

- [Find and replace](/editor/find-replace)
- [Autocompletion](/editor/autocomplete)
- [Formatting and line editing](/editor/formatting)
- [Snippets](/editor/snippets)
- [Ask AI to edit](/editor/ask-ai)
- [Command palette](/editor/palette)
- [Run queries](/run/)
