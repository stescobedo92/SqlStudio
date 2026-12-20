---
title: Changelog
description: Every SQL Studio version, newest first, with a summary of its changes and a link to its GitHub release.
---

# Changelog

Every SQL Studio version, newest first. Each entry summarizes the release notes and links to the GitHub release, where you can download the packages and `SHA256SUMS`. Before installing, see [Install](/guide/install) and [verify your download](/security#release-provenance).

::: info Versions without their own release
v0.4.0 and v0.6.1 were never published separately. Their changes shipped in v0.5.0 and v0.6.2.
:::

## v1.0.0

*Published December 20, 2026* · [Release](https://github.com/stescobedo92/SqlStudio/releases/tag/v1.0.0)

**Twelve features for daily work.** Every one of them keeps the existing safety rules: runs still pass the usual checks and the Production guard, and nothing reaches an AI provider until you send it.

- **Ctrl+Shift+P** opens the command palette: menu commands, tabs, snippets, recent queries and database objects in one box. See [Command palette](/editor/palette).
- **Ctrl+J** inserts a snippet with placeholders, and **Edit → Save selection as snippet…** saves your own. See [Snippets](/editor/snippets).
- A script with undeclared `@variables` asks for their values and sends them as typed parameters, never as SQL text. See [Query parameters](/run/parameters).
- The T-SQL analysis underlines problems as you type, with rules SQL001 to SQL008 and a **Problems** panel (**Ctrl+Shift+M**). An `UPDATE` or `DELETE` without `WHERE` asks before it runs. See [T-SQL analysis](/editor/analysis).
- Edit, add and delete rows of a keyed single-table result in the grid, then apply them in one transaction with **Ctrl+Shift+Enter**. See [Edit data in the grid](/run/edit-data).
- **Ctrl+Shift+E** exports every row to CSV, Excel or JSON through the usual checks. See [Export all rows](/run/export).
- The **Chart** tab draws bar, line, area, pie and scatter charts that follow the grid's sort and filter. See [Chart results](/run/charts).
- Pin a plan as a baseline and compare a later plan with it, operator by operator. See [Compare plans](/performance/compare-plans).
- **Ctrl+Shift+A** opens the Live Activity Monitor with sessions, blocking chains and top queries. See [Live Activity Monitor](/explore/activity-monitor).
- **Connection → Compare schemas…** compares two databases or schemas and opens a sync script that never runs on its own. See [Compare schemas](/explore/schema-compare).
- **Ctrl+K** asks the AI to rewrite the selection and shows the proposal as a diff. Accepting never runs it. See [Ask AI to edit](/editor/ask-ai).
- **Explain with assistant** in **Messages** attaches a failed run's error and SQL to the AI chat, with data values withheld unless you share results. See [Explain an error with the assistant](/ai/explain-error).

## v0.7.1

*Published December 20, 2026* · [Release](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.7.1)

**Documentation and updated components.**

- This documentation site, in English and Spanish.
- SqlClient 8.0 with MSAL 4.92 for Microsoft sign-in. TCP connections try every address of a server name in parallel, and pool waits count toward the connect timeout.
- Microsoft.Bcl.Cryptography 10.0.16, pinned for CVE-2026-128145, which SqlClient 8.0 would otherwise bring in.
- Current RustCrypto releases for the chat and query history encryption. Saved data and remembered passwords keep working.
- SMO 181.48 and Rust 1.100.1. A release build stops on a known high or critical .NET package vulnerability.

## v0.7.0

*Published December 20, 2026* · [Release](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.7.0)

**See how SQL Server runs a query.**

- **Ctrl+L** shows the estimated plan of the selection or the whole script. Nothing runs: SQL Studio parses every batch first and refuses a script that would switch the plan mode off. See [Execution plans](/performance/plans).
- **Query → Include actual plan** (**Ctrl+M**) captures the plans of a tab's runs. Those are ordinary runs, with the Production confirmation and the query history.
- The **Plan** tab shows operators with estimated and actual rows, cost share and subtree cost, and flags implicit conversions, missing indexes, spills, joins without a predicate and 10× misestimates.
- **Explain** opens the AI chat with the plan attached. Nothing is sent until you press **Send**. See [Explain a plan](/performance/explain).

**Protect Production connections.**

- Tag a connection **Development**, **Test** or **Production** with a coloured badge. See [Environment tags](/connect/environments).
- On Production, a script runs at once only when the T-SQL parser proves every statement read-only. Anything else asks **Run on Production** first. See [Production guard](/run/production).
- **Open transaction** in the status bar offers **Commit** or **Roll back**, and SQL Studio asks before a disconnect or exit would end a transaction. See [Transactions](/run/transactions).

**Write and navigate scripts faster.**

- **Ctrl+Space** suggests tables, views, procedures and columns. See [Autocompletion](/editor/autocomplete).
- **Ctrl+F** and **Ctrl+H** find and replace, **Ctrl+G** goes to a line, and a SQL Server error offers **Go to line**. See [Find, replace and go to line](/editor/find-replace).
- **Ctrl+Shift+F** formats SQL with the T-SQL parser without running it. See [Format SQL](/editor/formatting).
- **Ctrl+/** comments lines, **Tab** and **Shift+Tab** indent, **Enter** keeps indentation and **Ctrl+←/→** move by word.

**Work with results and past queries.**

- Sort, filter and summarize loaded rows without querying again. See [Results](/run/results).
- **Query → History…** (**Ctrl+Shift+H**) lists the scripts you ran, encrypted on this computer. See [Query history](/run/history).

## v0.6.2 {#v0-6-2}

*Published December 20, 2026* · [Release](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.6.2)

**Ask before Git runs repository code.** SQL Studio asks before Git uses a repository whose settings or hooks could run programs, a partial clone, or an `origin` that pushes to a folder on this computer. It never enters submodules or downloads missing objects while reading a repository. **Pull** and **Push** name the remote without credentials, and **Push** lists every destination. See [Work with Git](/git#the-trust-prompt).

**Review exactly what runs.** The SQL review keeps right-to-left text in the order SQL Server reads it, and **Allow once** becomes available only after the end of the SQL has been on screen. A block with invisible or ambiguous characters cannot run from the chat. Agent reads can name only inspected objects and earlier CTEs, and metadata, security, session and external functions are refused by name. Without a shared preview, the model no longer receives exact row counts or runtime error codes. **Copy** and **CSV** neutralize formula-like text, including text wrapped in quotes.

**Verify a download.** Each package carries a build provenance attestation you can check with `gh attestation verify`. Packages are built with a pinned Rust toolchain and without build caches, and a known advisory in a Rust dependency stops a release. See [Security](/security#release-provenance).

**Includes v0.6.1.** The agent recognizes complete tool requests that arrive with introductory text, handles several independent reads, read-only CTEs and batches of supported `SELECT` statements, discards responses cut short by the provider and retries the interrupted step up to twice. Each task allows up to eight read attempts and twelve model calls within ten minutes.

## v0.6.1

*Not published separately. Its changes are part of [v0.6.2](#v0-6-2).*

**More reliable AI queries.** Complete tool requests with introductory text are recognized. The agent can run several independent reads, read-only common table expressions and SQL Server batches made only of supported `SELECT` statements. A response cut short is discarded before execution, the interrupted model step can be retried up to twice while completed grids stay, and **Activity** shows retries and any unfinished task. Each approved task permits up to eight read attempts and twelve model calls within ten minutes, with a call reserved for the final answer. **Ask** still inspects schema without running result queries.

## v0.6.0

*Published December 18, 2026* · [Release](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.6.0)

**Work across tables in one task.** Choose a model next to the provider, select **Agent** and ask to open two tables and join them. After **Allow reads**, the agent looks up tables and views, searches by column, inspects declared keys and validates SQL against the database. A column name that fails validation can be corrected and retried. **Activity** shows the real steps, the executed SQL and the rows returned, and each successful read gets its own grid.

**Choose the access level.** **Ask** can use schema metadata to check SQL without fetching results. **Agent** could make up to four verified read attempts and eight model calls per task in this version. **Fix with Agent** opens a new approval for a failed read. Sharing a preview of up to five rows and six columns per result is optional and off by default. See [Agent tasks](/ai/agent).

## v0.5.0 {#v0-5-0}

*Published December 18, 2026* · [Release](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.5.0)

**Resume a chat.** **AI Chat → History** lists conversations for the current connection and database, with the question, provider, mode and time. Completed conversations are encrypted locally with a key from the operating system's credential store, up to 50 chats within 8 MiB. Attachments, grids and approvals stay out of the archive. Earlier versions did not save chats. See [Privacy](/ai/privacy#the-encrypted-chat-history).

**Follow progress in real time.** **Activity** shows the stages of a request, the elapsed time and the public response text as it arrives. **Thinking** names a reported stage while internal reasoning stays private. **Stop** cancels a request.

**Includes v0.4.0.** **Ask** and **Agent** modes, rendered Markdown, highlighted SQL and sign-in checks for Claude Code. Each query needs its own **Allow once**, including queries from a restored chat. **Send preview** shares up to five rows and six columns for a follow-up.

## v0.4.0

*Not published separately. Its changes are part of [v0.5.0](#v0-5-0).*

**Run SQL from AI Chat.** **Agent** mode can open a query review, or you can select **Run** on a SQL block. Check the server, database and full SQL, then choose **Allow once** or **Dismiss**. Results appear in the chat and in **Results**, and stay local unless you choose the sharing option or **Send preview** (up to five rows and six columns of the first result set). **Ask** supports explanations and read-only queries. Changes need explicit permission for a single reviewed block.

**Rendered replies and sign-in.** The chat renders headings, lists, emphasis and highlighted code, with buttons to copy blocks and insert SQL in the editor. The Claude subscription option requires an active Claude Code session, checked before sending and again before running approved SQL.

## v0.3.1

*Published December 18, 2026* · [Release](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.3.1)

**Sign in to AI Chat with your own account.** Select **ChatGPT** or **Claude** to use existing sessions in the official Codex CLI and Claude Code clients, which handle sign-in in your browser. Leave the model on `auto` for the client's default. SQL Studio checks sign-in before every message and never switches to API billing automatically. **Ollama · local**, **OpenAI · API** and **Claude · API** remain available. **Attach current tab** shares the selected SQL or the current tab for one request. See [Set up the assistant](/ai/).

## v0.3.0

*Published December 18, 2026* · [Release](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.3.0)

**Faster results and more control over previews.** The grid shows the first rows before the batch finishes. Choose 20, 100 or 1,000 preview rows from **Query**. A simple `SELECT * FROM table` on SQL Server requests only the visible row limit plus one by default, and switching objects cancels a superseded automatic preview. On macOS, the title and menus leave room for the window controls.

**Object Explorer.** Expand tables and views to inspect columns, filter object names, explore programmability and security, and open read-only snapshots for Query Store, activity and Extended Events. Diagram reports show saved diagrams and foreign keys. Right-click tables and views to generate scripts for review. **New Database** and **New Database Azure** create databases. See [Object Explorer](/explore/) and [Explorer reports](/explore/reports).

**Git and AI Chat.** Select, clone or initialize a Git repository, browse SQL files and commit the current saved script, with confirmations for pull and push. Choose OpenAI, Claude or local Ollama in the right panel, review the prompt and optionally attach the SQL selection or tab. Replies never execute automatically.

## v0.2.0

*Published December 18, 2026* · [Release](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.2.0)

**Saved connections.** SQL Studio restores saved profiles and reconnects on startup. Double-click a disconnected server to reconnect. SQL authentication can use the system credential store. **New Query**, **Disconnect** and **Delete connection** are available from Object Explorer. Connect once after upgrading to save profiles from earlier versions. See [Saved connections](/connect/saved-connections).

**JSON results.** **JSON** beside **Results** previews the loaded rows as a formatted array, and **Copy JSON** copies them with numbers, booleans and nulls typed.

## v0.1.3

*Published December 18, 2026* · [Release](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.1.3)

SQL Studio ships as a disk image for macOS 14 or later, for Apple silicon and Intel, with the database driver and .NET included. The build uses an ad hoc signature without a Developer ID or notarization, so the first launch may need **Open Anyway**. Windows and Linux archives keep the `driver` folder beside the executable and need the .NET 10 runtime or a newer major runtime.

## v0.1.2

*Published December 18, 2026* · [Release](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.1.2)

Click a table or view in **Object Explorer** to load up to 100 rows without pressing **F5**. The editor shows the generated `SELECT`, and the results pane opens. Clicking the same object again refreshes its preview, a running query delays the preview of the last selected object, and stored procedures open for review. Previews work on SQL Server, Azure SQL and the SQLite sample.

## v0.1.1

*Published December 18, 2026* · [Release](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.1.1)

The same blue database icon appears in all four packages, the title bar, the connection dialog and **Help → About**: six icon sizes on Windows, a high-resolution icon on macOS, and a desktop entry with a 512-pixel icon on Linux.

## v0.1.0

*Published December 18, 2026* · [Release](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.1.0)

The first public release: a native desktop query editor for Windows, Linux and macOS. Connect to SQL Server with Windows authentication, SQL logins or Microsoft Entra ID, and to Azure SQL with a logical server name and database. Browse objects, edit several scripts and run a selection with **F5**, with `GO` and `GO n` batches. Inspect multiple result sets, read server messages and export loaded rows to CSV. Choose English or Spanish and a light or dark theme in **View**, and try the in-memory SQLite sample without a server.
