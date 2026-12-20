---
title: Query history
description: Find, reopen, copy and delete the scripts you ran from the editor. Learn what is recorded, how the history is encrypted and bounded, and how to turn recording off.
---

# Query history

SQL Studio keeps an encrypted history of the scripts you run from the editor. Use it to find the query you ran yesterday, reopen it in a new tab or copy it, without ever running anything by accident.

**What you'll learn**

- What the history records and what it leaves out.
- How to search, open, copy, delete and clear entries.
- How entries are stored, encrypted and bounded.
- How to stop recording.

## Open the history

Choose **Query → History…** or press **Ctrl+Shift+H**. Press **Ctrl+Shift+H** again, **Esc** or **×** to close it.

![The Query history dialog with a search box, a list of entries with their time, server, database, duration and outcome, and the Clear all, Delete, Copy SQL and Open in new tab buttons](/screenshots/en/query-history.png)

Entries are listed newest first. Each shows:

- A check mark for a successful run or a red **×** for a failed one.
- The first line of the script that has text.
- A details line with the local start time, the server, the database, the duration and the outcome. For example: `Dec 18, 14:05:12  ·  sqlhost  ·  Sales  ·  38 ms  ·  3 results · 1012 rows`.

| Outcome | Shown as |
| --- | --- |
| One result set | `60 rows` |
| Several result sets | `3 results · 1012 rows` |
| Rows changed | `15 rows affected` |
| No rows and no changes | `Completed` |
| An error | `Failed:` and the first line of the error |
| A script too long to keep whole | `truncated, copy only` |

The local sample appears as **Local sample** instead of a server name.

## What is recorded

SQL Studio records a script when you run it from the editor with **F5**, **Ctrl+Enter**, **Execute** or **Query → Execute**, and **Query → Save query history** is on. That includes:

- Runs of a selection. The entry holds the selected text, exactly as it ran.
- Runs on Production that you confirmed with **Run on Production**.
- Runs with **Include actual plan** or **I/O and time statistics** on.

These are not recorded:

| Not recorded | Why |
| --- | --- |
| Object Explorer previews, reports and **Properties** | SQL Studio generated them. |
| Column lookups for autocompletion and other metadata queries | They are not your scripts. |
| Queries run by the AI chat or the agent | The chat keeps its own history. |
| **Display estimated plan** (Ctrl+L) | Nothing is executed. |
| **Commit** and **Roll back** from the transaction badge | Fixed statements, not scripts. |
| A Production run you cancelled | It never ran. |
| The sample's automatic sales query at startup | You didn't run it. |

An entry holds the SQL exactly as it ran, which can include values you typed. It never holds a password, a token or a connection string beyond what the SQL text itself contains. It keeps the server and database names, never the login.

A run with [parameters](/run/parameters) is recorded with its `@names`, as you wrote it. The values you gave in the parameters dialog are never recorded.

## Find an entry

Type in the search box. The list keeps entries whose SQL, server, database or error contains the text, ignoring case. For example, `orders` finds every script that mentions the `Orders` table, and `208` finds runs that failed with SQL Server error 208.

| Keys | Action |
| --- | --- |
| Typing | Edits the search |
| **Up** / **Down** | Select the previous or next entry |
| **Page Up** / **Page Down** | Move one page |
| **Enter** or double-click | **Open in new tab** |
| **Ctrl+C** | **Copy SQL**, when no search text is selected |
| **Esc** | Close the history |

## Open, copy and delete

| Button | What it does |
| --- | --- |
| **Open in new tab** | Inserts the SQL into a new tab of the selected connection. It never runs it. |
| **Copy SQL** | Copies the SQL to the clipboard. |
| **Delete** | Removes the selected entry. |
| **Clear all…** | Asks **Clear query history?** · **This removes every entry on this device.** and removes every entry after you choose **Clear all**. |

::: warning Check the connection
**Open in new tab** opens the script on the connection that is selected now, which may not be the one it originally ran on. Check the server, the database and the environment badge before you press **F5**.
:::

## Bounds

| Limit | Value |
| --- | --- |
| Entries | 500 |
| Total text | 4 MiB |
| One script | 256 KiB |

When either total is reached, the oldest entries expire first. A script larger than 256 KiB keeps its beginning and ends with the marker `-- [SQL Studio history: script truncated]`. Such an entry shows **truncated, copy only**: you can copy it, but **Open in new tab** is disabled, so an incomplete script is never mistaken for the real one.

## Storage and encryption

The history stays on this computer and is never sent to an AI provider. It is saved as `query-history-v1.bin`, beside the chat archive:

| System | Folder |
| --- | --- |
| Windows | `%LOCALAPPDATA%\stescobedo92\SqlStudio\data` |
| macOS | `~/Library/Application Support/com.stescobedo92.SqlStudio` |
| Linux | `~/.local/share/sqlstudio` |

The file is encrypted with XChaCha20-Poly1305. Its random key lives in the operating system's credential store under `com.stescobedo92.sqlstudio`, as `query-history-v1`, separate from the chat archive's key. Every write uses a fresh nonce and replaces the file in one step. A file that fails authentication, for example because it was edited, is refused and never overwritten.

If the credential store or the file is unavailable, the dialog says **Changes in memory only. Reopen to retry.** in red. New entries are kept in memory and saved when a later attempt succeeds. SQL Studio asks before you exit while changes are still only in memory.

## Stop recording

Turn off **Query → Save query history**. The check mark disappears and new runs are no longer recorded. The dialog then says **Recording is off. Turn on Query → Save query history.**

The setting persists across launches. Saved entries stay until you delete them; use **Clear all…** to remove them.

## Next steps

- [Run queries](/run/)
- [The Production guard](/run/production)
- [Files and storage](/reference/files)
