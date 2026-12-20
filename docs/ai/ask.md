---
title: Ask mode
description: Ask the assistant about your SQL, attach the current tab or a selection, read rendered answers, copy or insert SQL blocks, and run a block only after a full review with Allow once.
---

# Ask mode

**Ask** is the assistant's conversation mode. Use it to explain a query, write a new one, find a bug or check an idea. On a connected tab, the assistant can also look up your schema and validate the SQL it proposes, without reading any rows. Nothing it writes runs by itself: a SQL block runs only after you open its review and choose **Allow once**.

**Prerequisites**

- A provider set up and ready. See [Set up the assistant](/ai/).
- A connection, if you want answers checked against your schema or want to run a block. The SQLite sample works.

## Ask a question

1. Open **AI Chat** in the toolbar.
2. Select **Ask** at the top of the chat. Next to it, a green database icon shows the active database, or a **Connect** button if the tab is not connected.
3. Optionally attach SQL (see [Attach the current tab or a selection](#attach-the-current-tab-or-a-selection)).
4. Type in **Ask a question…** and press **Send** (or **Enter**).

![The AI chat in Ask mode with a rendered answer and a SQL block](/screenshots/en/ai-ask.png)

What happens next depends on the connection:

| The tab is | When you press **Send** |
| --- | --- |
| Not connected | The question goes straight to the provider with your attachment, if any. |
| Connected | **Allow this task?** opens with **Ask · inspect schema** selected. Choose **Use schema**. |

### Use schema

With **Use schema**, the assistant works on the connected database for this one question. It can:

- search tables, views and columns by name,
- describe up to four tables at a time, with their columns, data types, primary keys and declared foreign keys, and
- validate the SQL it proposes. SQL Studio checks the statement against the database without reading rows. If a column or table does not exist, the assistant gets the error number and corrects its SQL.

It cannot run queries or see your data. Its answer ends with the verified query in a SQL block. The dialog also shows the database, server, provider, model and tab, so check them before you agree. If you select **Agent · allow read-only queries** instead, the chat switches to Agent mode; see [Agent tasks](/ai/agent).

### While the assistant answers

The bottom of the panel shows the current stage, such as **Checking sign-in**, **Sending question**, **Thinking** or **Writing response**, and the elapsed time. The answer appears as the provider writes it. **Thinking** only names a stage that the client reports: internal reasoning is never shown.

**Stop** cancels the request. Your question goes back to the message box so you can edit and resend it.

## Attach the current tab or a selection

Below the conversation, a checkbox row offers your SQL:

| Label | Shares |
| --- | --- |
| **Attach current tab · ‹tab›** | The whole script of the current tab. |
| **Attach selection · ‹tab›** | Only the selected text, when you have a selection. |

Click the row to check it. The attachment goes with the next message only, then the box clears. It is limited to 32 KiB (*Select up to 32 KiB of SQL.*). Your message itself can have up to 96,000 bytes.

Each message also carries up to five recent exchanges of this tab's conversation, so you can ask follow-ups such as *Now group it by month*.

::: tip Name your tables
If you do not attach anything, name the tables in your question. On a connected tab, the assistant looks up the names you mention. If you opened a table preview in this tab, the assistant also knows which table "this table" means.
:::

## Read the answer

Answers are rendered Markdown: headings, **bold**, *italics*, `inline code`, bulleted and numbered lists, task lists, quotes, tables and rules. Links appear in colour but never open, images are never loaded and HTML is not rendered.

Code blocks have a header with their language and up to three buttons:

| Button | Tooltip | What it does |
| --- | --- | --- |
| Copy | **Copy code block** | Copies the block. Available on every block. |
| Insert | **Insert SQL into the editor** | Inserts the SQL at the cursor in the current tab. It never runs it. |
| **Run** | **Review SQL before execution** | Opens a review of this block. See [Run a block](#run-a-block). |

SQL blocks get syntax highlighting. **Insert** and **Run** appear only on a complete SQL block: a block marked `sql`, `t-sql`, `tsql`, `mssql`, `sqlite` or `sqlserver`, with a closing fence, that is not empty and contains only characters the review can show (see [Characters that block running](#characters-that-block-running)). A block that is still being written has no buttons.

**Copy** at the bottom of the panel copies the last answer.

## Run a block {#run-a-block}

1. Click **Run** on a SQL block. It is available while the connection is idle.
2. **Allow this query?** opens. It shows the database and server, then the SQL exactly as SQL Server will read it, then the provider and the access level: **Read only** (blue) or **Read and write** (red).
3. Read the SQL to the end. If it is longer than the dialog, **Allow once** stays disabled and the dialog says **Scroll to the end to allow.** Scroll with the mouse wheel until the last line has been on screen. Scrolling back up to reread it keeps **Allow once** available.
4. Click **Allow once** to run it, or **Dismiss** (or **Esc**) to close the review. The keyboard never chooses **Allow once** for you: **Enter** does nothing in this dialog.

![The Allow this query? review with the SQL and the Allow once button](/screenshots/en/ai-run-block.png)

In Ask mode, the dialog adds **Results stay in SQL Studio in Ask mode.** and runs the block read-only.

### What read-only means

Without permission to change data, SQL Studio runs a block only if it is a single read:

- **SQL Server:** one batch, run once, with exactly one `SELECT` and no `INTO`. It refuses data-changing table sources, `NEXT VALUE FOR`, `OPENROWSET`, `OPENQUERY`, `OPENDATASOURCE`, bulk reads, tables in another database or on a linked server, and method calls.
- **SQLite sample:** a statement that only reads. `ATTACH`, `DETACH`, `PRAGMA` and `load_extension` are always refused.

Anything else stops with *Read-only mode requires a single SELECT. Review the SQL and explicitly allow changes to run other commands.* Only Agent mode offers **Allow changes for this block only**. See [Agent tasks](/ai/agent#allow-changes-for-this-block-only).

### Where the result goes

The result appears in two places:

- **In the chat**, as a short preview: **Result · ‹database› · ‹time› ms**, the column names, and up to 5 rows and 6 columns, with long values shortened. A single value is shown on one line. When there is more, the preview ends with **Preview · See Results**.
- **In the Results grid**, in full, within the usual [result limits](/run/results).

The editor keeps your script. In Ask mode the result stays on your computer: the provider does not see it.

### Rules for a reviewed run

- The approval covers this block, this session and this database only. If the database changed since the question, the chat says **The database changed. Ask again in this database.**
- If another query is running, the chat says **Wait for the current query.**
- Runs from the chat are not recorded in the [query history](/run/history). They do not use the Production confirmation either: this review is the confirmation, so read the server and database in it. See [Production guard](/run/production).
- Each run needs its own approval, including blocks in a chat you reopen from **History**.

## Characters that block running {#characters-that-block-running}

The review must show every character the way SQL Server reads it. A SQL block can run from the chat only if it contains letters, digits, punctuation, symbols, ordinary spaces, tabs and line breaks, with at most three combining marks on a letter. Right-to-left text is allowed and shown in the order it runs.

A block loses **Run** and **Insert** if it contains, for example:

| Character | Why |
| --- | --- |
| Zero-width or invisible characters, such as U+200B and the byte order mark | They change the SQL without showing. |
| Direction marks and overrides, such as U+200E, U+200F, U+202E and U+2066–U+2069 | They can reorder what you see. |
| A lone carriage return, U+2028 or U+2029 | SQL ends a `--` comment there while the screen shows no new line. |
| Spaces other than U+0020, such as a no-break space | SQL Server does not read them as spaces. |
| More than three combining marks on one letter, or enclosing marks | They draw over neighbouring lines. |
| Letters that draw nothing, such as the Hangul filler, and variation selectors | They are invisible. |
| Some very wide glyphs, private-use and unassigned code points | The dialog cannot show them reliably. |

Such a block still has **Copy**. If you trust it, paste it into the editor, look at it there and run it yourself.

## Send preview

In Ask mode, results stay local. In Agent mode, after a successful reviewed run, **Send preview** appears at the bottom of the panel. It sends the provider your original question, the SQL and a preview of up to 5 rows and 6 columns (values over 96 characters shortened), so the assistant can answer from the result. The whole context is limited to 32 KiB. You can also check the sharing option in the review to send it automatically after the run. See [Privacy](/ai/privacy).

## Examples, from simple to complex

These use the SQLite sample, which has `Customers`, `Products`, `Orders` and the `Sales` view.

### 1. Explain a query

Paste this into a tab, check **Attach current tab** and ask *Explain this query and each output column.*

```sql
SELECT City, COUNT(*) AS Orders, ROUND(SUM(Total), 2) AS Revenue
FROM Sales
GROUP BY City
ORDER BY Revenue DESC;
```

### 2. Write a query against the real schema

On the connected sample, ask *Which product sold the most units in November 2026?* and choose **Use schema**. The assistant looks up `Orders` and `Products`, checks its SQL and answers with something like:

```sql
SELECT p.Product, SUM(o.Quantity) AS Units
FROM Orders AS o
JOIN Products AS p ON p.Id = o.ProductId
WHERE o.OrderDate >= '2026-11-01' AND o.OrderDate < '2026-12-01'
GROUP BY p.Product
ORDER BY Units DESC
LIMIT 1;
```

### 3. Run the answer

Click **Run** on the block, read it, scroll to the end and choose **Allow once**. The top product appears in the chat and in **Results**.

### 4. Fix a failing query

Select a query that fails, check **Attach selection** and ask *Why does this fail and how do I fix it?* Include the error from **Messages** in your question. For a query the assistant proposed and you ran, **Fix with Agent** can do this in one step; see [Agent tasks](/ai/agent#fix-with-agent).

## Troubleshooting

| Message or problem | What to do |
| --- | --- |
| **Keep your message under 96,000 bytes.** | Shorten the question. |
| **Select up to 32 KiB of SQL.** | Attach a smaller selection. |
| No **Run** button on a block | The block is not marked as SQL, is incomplete, or has characters that block running. Use **Copy**. |
| **Run** is greyed out | The connection is busy, or a request is still running. |
| **Wait for the current query.** | Another query uses the connection. Wait for it. |
| **The database changed. Ask again in this database.** | The block was written for another database. Ask again. |
| *Read-only mode requires a single SELECT…* | The block is not a single read. Review it, or use Agent mode with **Allow changes for this block only**. |
| **Sign in again.** | The provider session ended. See [Set up the assistant](/ai/). |

## Next steps

- Let the assistant query your database in [Agent tasks](/ai/agent).
- Read exactly what each provider receives in [Privacy](/ai/privacy).
- [Explain an execution plan](/performance/explain).
