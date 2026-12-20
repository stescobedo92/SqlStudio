# <img src="assets/app/sql-studio.png" width="36" height="36" alt=""> SQL Studio

SQL Studio is a desktop query editor for **Microsoft SQL Server and Azure SQL Database**. Browse database objects on the left, edit a script above the results, and switch between the grid and server messages without leaving the query tab.

**[Documentation](https://stescobedo92.github.io/SqlStudio/)** · [Download the latest release](https://github.com/stescobedo92/SqlStudio/releases/latest) · [Report an issue](https://github.com/stescobedo92/SqlStudio/issues)

![SQL Studio in light mode, with Object Explorer, a sales query and the result grid](docs/studio.png)

## Run SQL Studio

Download the package for your computer from [GitHub Releases](https://github.com/stescobedo92/SqlStudio/releases/latest). Compare its SHA-256 digest with the matching filename in `SHA256SUMS` on the same release. Releases after v0.6.1 also carry a build provenance attestation. With the [GitHub CLI](https://cli.github.com/), `gh attestation verify <file> --repo stescobedo92/SqlStudio` confirms that this repository's workflow built the file.

| System | Package suffix | How to start |
| --- | --- | --- |
| macOS 14+ on Apple silicon | `macos-arm64.dmg` | Open the disk image and drag **SQL Studio** to **Applications**. |
| macOS 14+ on Intel | `macos-x64.dmg` | Open the disk image and drag **SQL Studio** to **Applications**. |
| Windows x64 | `windows-x64.zip` | Extract the full archive and open `sql-studio.exe`. |
| Linux x64 | `linux-x64.tar.gz` | Extract the full archive and run `./sql-studio` from a graphical desktop. The build targets Ubuntu 24.04. Install fontconfig and a monospace font such as DejaVu Sans Mono. |

**Windows and Linux** require the [.NET 10 runtime](https://dotnet.microsoft.com/download/dotnet/10.0) or a newer major runtime. Keep the `driver` directory beside the executable. Windows packages do not carry a publisher signature.

**macOS** packages include the database driver and .NET. Eject the disk image and launch **SQL Studio** from **Applications**. To choose the right download, open **Apple menu → About This Mac** and look for an Apple chip or an Intel processor.

On every platform, **Local sample (SQLite)** creates an in-memory database with 60 fictional sales. Closing the sample session discards changes.

### First launch on macOS

If you saved the disk image in Downloads, you can check its digest in Terminal before opening it.

```sh
shasum -a 256 ~/Downloads/sql-studio-v*-macos-*.dmg
```

A matching digest confirms that the file matches the published download. SQL Studio uses an ad hoc signature and has no Apple Developer ID signature or notarization. Gatekeeper may still say Apple could not verify the app.

If you trust the source and the digest matches, try to open the installed copy in **Applications**. After a verification alert, dismiss it and immediately check **System Settings → Privacy & Security → Security** for **Open** next to SQL Studio, then **Open Anyway**. Some versions show **Open Anyway** directly. [Apple documents this exception](https://support.apple.com/guide/mac-help/mh40616/mac) and the roughly one-hour window after a launch attempt.

If the button is missing after a fresh attempt on a managed Mac, ask your administrator whether exceptions are allowed. Stop if the digest differs, the app is damaged or macOS says it will harm your computer. [Apple describes the different alerts and restrictions](https://support.apple.com/en-us/102445).

### Linux application menu

To show SQL Studio in your application menu and associate its icon with X11 and Wayland windows, keep the extracted folder in a permanent location. Run these commands from inside it with `~/.local/bin` on your desktop session's `PATH`.

```sh
data="${XDG_DATA_HOME:-$HOME/.local/share}"
mkdir -p "$HOME/.local/bin"
ln -s "$PWD/sql-studio" "$HOME/.local/bin/sql-studio"
install -Dm644 share/applications/*.desktop -t "$data/applications"
install -Dm644 share/icons/hicolor/512x512/apps/*.png -t "$data/icons/hicolor/512x512/apps"
```

If you move the extracted folder, update the symbolic link to its new location.

## Try a query

Select **New query** on the sample connection, paste this query and press **F5**.

```sql
SELECT City, COUNT(*) AS Orders, ROUND(SUM(Total), 2) AS Revenue
FROM Sales
GROUP BY City
ORDER BY Revenue DESC;
```

Use **View** to choose **Light theme** or **Dark theme** and **English** or **Español**. English and the light theme are the defaults. Both settings persist across launches. Switching languages preserves SQL text, result data and database object names.

![SQL Studio in dark mode showing the same query and results](docs/dark.png)

## Connect to a server

Choose **Connect**, select a sign-in method and enter the server and database. Check the active server and database before running a script. The first query on a real connection is ready for review and only runs when you ask.

| Sign-in method | Connection details |
| --- | --- |
| Windows | Use a hostname or `server\instance`. Integrated authentication uses the current Windows identity. On Linux and macOS it requires [Kerberos configuration](https://learn.microsoft.com/en-us/sql/connect/ado-net/sql/authentication-sql-server) and a valid ticket. |
| SQL Server | Enter a SQL login and password. The instance must allow SQL authentication. |
| Microsoft Entra ID | Enter a server configured for Entra authentication. Optionally provide your account as a sign-in hint. Complete Microsoft sign-in and any MFA challenge. |
| Azure SQL | Enter the logical server name or a host such as `example.database.windows.net`, the target database and an optional Entra account. SQL Studio uses encrypted TCP and Microsoft Entra interactive sign-in. |

For **Azure SQL Database**, your client must be able to reach the SQL endpoint and your identity must have access to the selected database. Open another connection to work in a different database. Azure SQL Database [does not switch databases with USE](https://learn.microsoft.com/en-us/sql/t-sql/language-elements/use-transact-sql).

SQL Studio requests encrypted connections and validates server certificates by default. **Trust server certificate** skips validation for a known test instance. Entra connections always validate the certificate. SQL Studio passes the SQL password through a private pipe to the driver and clears the field on submission. Microsoft sign-in services may maintain their own session state.

### Manage saved connections

SQL Studio remembers each successful connection on this computer. At startup it restores the list and tries to open fresh sessions in the background. It never replays scripts from a previous session. Windows authentication uses your current identity. Entra ID and Azure SQL can request sign-in or MFA again.

- **Double-click** a disconnected server to reconnect. A single click selects the profile or expands its databases.
- **Right-click → New Query** on a server or database to open a blank editor. For a different database, SQL Studio waits for the switch to succeed. All tabs on that connection share the selected database.
- **Disconnect** ends the session and keeps its profile and open tabs. **Delete connection** asks for confirmation before removing the local profile, saved SQL password and tabs. It leaves the remote server and databases untouched.
- **Right-click → Environment** tags a saved connection as **Development**, **Test** or **Production**. The connect form offers the same choice. The tag appears as a green, amber or red badge in the status bar, on the server in Object Explorer and under each of its tabs.
- After deleting the sample, choose **Connection → Open local sample** to bring it back.

The local `connections.json` file contains server, database, account, environment tag and connection options. Files from earlier versions load unchanged. **Remember password** is checked by default for SQL authentication and uses Windows Credential Manager, macOS Keychain or a Linux Secret Service provider. Passwords and Entra tokens are excluded from the profile file. If you clear that option or the secure store is unavailable, double-click the profile and enter the password when prompted. Profiles created before this feature must be connected once to be saved.

### Troubleshoot sign-in

If sign-in fails, open **Details** to read the driver message. Remove identifying information before sharing diagnostics. On Windows, interactive sign-in uses [Web Account Manager](https://github.com/dotnet/SqlClient/blob/v7.1.2/src/Microsoft.Data.SqlClient.Extensions/Azure/src/PackageReadme.md#interactive-authentication-in-windowless-windows-hosts) with the SQL Studio window as its parent. On other platforms, follow the browser prompt.

## Explore and manage databases

Right-click a connected server, **Databases** or a database to choose **New Query** or **New Database**. Azure SQL Database connections show **New Database Azure**. Check the server in the dialog before choosing **Create**. The Azure action uses a connection to `master`, requires database creation permissions and can incur charges at Azure's default service level. Open the new Azure database from the database selector. The SQLite sample cannot create server databases.

- Click a table or view name to preview rows. Use the arrow beside it to load columns, keys and indexes. **Properties** opens a read-only metadata query.
- Right-click an object and pick **Script Table as** or **Script View as**. Choose the desired action and send the generated script to a new tab, the clipboard or a file. Review it before execution. SQL Server Management Objects produces the schema scripts. Table alterations and DML are templates. Replace placeholders and review the conditions, especially the `WHERE 1 = 0` guard on updates and deletes.
- Filter names with the funnel button. Inspect object details, running requests, stored procedures, functions, synonyms, external resources, Query Store, files and database permissions from the explorer. The diagram reports list saved diagrams and foreign keys. XEvent reports read existing sessions, targets and recent ring-buffer events on demand. Run a report again to refresh it. Available data depends on server capabilities and permissions.
- **Connection → Compare schemas…** compares two SQL Server databases, or two schemas such as `dev` and `test` of one database. It reads each side with fixed, read-only catalog queries whose database and schema names travel as parameters, one connection at a time, and lists tables, views, functions, procedures and triggers as only in source, only in target or different, with a diff of each object's script. Columns compare by type, length, precision, scale, nullability, identity, computed definition and default, along with keys, indexes, foreign keys and checks; module definitions ignore spacing and keyword case. **Open sync script** opens, in a new tab of the target connection, a script in dependency order that would make the target match the source: `CREATE` for missing objects, `CREATE OR ALTER` for modules, column changes and constraint rebuilds, with bracket-quoted names. It never runs. Its header asks you to review it, back up the target and run it on the target connection, and `DROP TABLE`, `DROP COLUMN`, narrowing type changes and other drops stay commented out with a data-loss warning unless you tick **Include drops and changes that lose data**. Running it goes through the T-SQL analysis and the Production guard like any script.
- **Connection → Live Activity Monitor** (**Ctrl+Shift+A**) opens a tab that refreshes every 2, 5 or 10 seconds while it is on screen, with each session's login, host, program, database, status, command, wait, blocker, CPU, reads, elapsed time and SQL. **Blocking** draws the chains from the head blocker, and **Top queries** lists Query Store's top queries by CPU, duration or reads. SQL Studio's own session is never listed, the queries are fixed, read-only DMV SQL, and a refresh waits while the connection runs a query. **Open SQL in new tab** never runs the SQL. **Kill session…** names the session first, asks again on **Production**, refuses SQL Studio's own and system sessions, and builds `KILL` only from a whole number the driver checks.

## Work with Git

Install Git and configure its identity and credential helper. Choose **Select Repository** in the status bar or open the **Git** menu. Open a trusted checkout, clone an HTTPS URL into a parent folder or initialize a folder and connect an HTTPS remote as `origin`. Keep credentials out of URLs.

A repository can tell Git to run programs through its own settings and hooks. When SQL Studio finds any in a folder it did not create, it names them and asks before Git uses that repository. It also asks about a partial clone and about an `origin` that pushes to a folder on this computer, because the hooks of a repository in that folder would run on a push. Choose **Trust** only for a source you know. The answer lasts until you quit, and repositories you clone or create here need no question. SQL Studio never enters submodules and never downloads missing objects while it reads a repository.

The right panel lists SQL files and Git status. Open a file to review it, save the tab in the repository, then use **Commit tab** to commit that file alone. **Pull** uses fast-forward only. Reopen scripts after pulling to see changes on disk. **Push** sends the current branch and its commits to `origin` after confirmation and needs a remote with that name. Each confirmation names the remote without credentials, and **Push** lists every destination when `origin` has more than one.

## Ask an AI assistant

Open **AI Chat** in the toolbar. Choose **ChatGPT** or **Claude** to use your own account through an official client installed on this computer. The client manages sign-in and credentials. Your plan must include access to the client and model. Provider limits and any extra usage settings apply.

| Selection | How to connect |
| --- | --- |
| ChatGPT | Install the [Codex CLI](https://developers.openai.com/codex/cli/). Click **Sign in with ChatGPT** or run `codex login` and choose ChatGPT. |
| Claude | Install [Claude Code](https://code.claude.com/docs/en/setup). Sign in through Claude Code with your own Claude account, or run `claude auth login --claudeai`. |

Finish sign-in in your browser. If you signed in from a terminal, click **Refresh**. When the panel shows **Signed in**, choose a model next to the provider. Use `auto` for the client's default or enter a custom model ID in **Settings**. The menu offers presets. Availability depends on the installed client and your plan. You can switch models between questions. Each task keeps its selected model until it finishes. SQL Studio checks the client session again before each send. If access expires, sign in again. The app never switches to an API key automatically.

![Claude Code sign-in in the SQL Studio side panel](docs/sign-in.png)

For local inference or separate API billing, choose one of the following options explicitly.

| Selection | Setup |
| --- | --- |
| Ollama · local | Run Ollama on `127.0.0.1:11434` and enter the name of an installed model. |
| OpenAI · API | In **Settings**, enter a session key or set `OPENAI_API_KEY` before launching SQL Studio. Select a model that supports Chat Completions. |
| Claude · API | In **Settings**, enter a session key or set `ANTHROPIC_API_KEY` before launching SQL Studio. Select a model that supports the Messages API. |

SQL Studio sends Ollama requests to whichever process listens on that local port and cannot tell Ollama from another program. On a computer you share, start Ollama under your own account before you choose it. A different process on the port would receive your prompts and schema, and its replies would direct the agent's reads.

### Resume a conversation

Open **AI Chat → History** and select a conversation for the current connection and database. The newest chats appear first, with the opening question, provider, mode and local time. A conversation that is still open takes you to its tab. Otherwise it opens in the current tab. Use **+** to start a new conversation or **×** on a history row to delete it after confirmation.

SQL Studio saves completed questions and replies locally starting with v0.5.0. It keeps up to 50 conversations and 8 MiB of text in total, with up to 100 exchanges and 1 MiB per conversation. Older entries expire first. The archive is encrypted with XChaCha20-Poly1305 using a random key in the operating system's credential store. If storage is unavailable, **History** warns you that changes are in memory. Reopen it to retry before quitting.

The archive excludes separate SQL attachments, execution plan attachments, result grids, approvals, account credentials and API settings. Questions and answers can still contain sensitive text or values. Loading a chat never submits a prompt or runs SQL. When you send the next message, the selected provider receives up to five recent exchanges within the message size limit.

![Chat history for the current database](docs/history.png)

### Run a database task

1. Open a table or view and check the database next to **Agent**. You can also use an ordinary query tab and name the objects in your message. Select **Attach current tab** to share the editor text once, or highlight some SQL to attach only the selection.
2. Choose **Agent** and ask, for example, “Show the first five orders and customers in separate grids, then join them using the actual foreign key.” Click **Send**.
3. Review the database, server, tab and model. **Allow reads** grants permission for this task alone. For help writing SQL, choose **Ask** and **Use schema**. In that mode the assistant can inspect metadata and validate proposed queries without fetching their results.
4. Expand **Activity** to follow the catalog search, column and foreign key inspection, model calls, SQL checks, corrections and execution. Read the result previews in chat and switch between result sets in **Results**. The editor keeps your original script.

SQL Studio looks up names in the connected database. The assistant can search for tables, views and columns, inspect key relationships and submit a single read-only query per step. SQL Server checks object and column references before execution. A rejected query returns a diagnostic so the assistant can adjust its SQL.

An agent read can name only inspected tables and views, plus common table expressions declared earlier in the same query. It can call aggregate, string, date, math, conversion and JSON functions. Functions that return metadata, security or session details, or that call external models and services, are refused. If you ran a suggested `SELECT` manually and it failed, choose **Fix with Agent** to start a new review.

Each task allows up to 12 model calls and eight read attempts in ten minutes. One call is reserved for the final answer when the task reaches its limit. Each call, including retries, can count against your plan or API quota. If a provider cuts off a response, SQL Studio discards the incomplete instruction and can request a shorter, complete step up to twice. Completed reads and their grids remain available, and Activity identifies the interrupted step.

Read-only common table expressions (`WITH … SELECT`) can reference inspected tables and views. Ordinary SQL examples in a reply stay available for manual review. **Stop** cancels a running request. The footer shows elapsed time and public events reported by the client, including **Thinking** when available. Internal reasoning stays private.

![SQL Studio inspecting a foreign key and counting orders with matching customers](docs/assistant.png)

### Control access to your data

The selected provider receives the prompt, recent conversation, SQL dialect and any attachment. Database tasks also share relevant schema information, generated SQL, validation codes and result column names. A table preview identifies its active object, even when you leave the SQL attachment off.

An execution plan attached with **Explain** sends its text summary, never the XML. Its actual row counts and parameter values follow the same consent as result values: they go only when you select the sharing option while approving the task. See [Execution plans](#execution-plans).

Result values stay local by default. Without sharing, the model learns only whether each result is empty, has one row, has several rows or reached the display limit. A query that fails while reading rows reports a generic error. A model that set out to do so could still infer a little about your data from those signals, so choose **Ask** or a restricted database account when that matters. To let the model analyze values, select the sharing option when approving the task. It includes the exact row count and up to five rows and six columns from each result with long values shortened. A count query returns one row. The actual count appears in SQL Studio even when the model cannot see that value.

**Run** on a completed SQL block opens a separate review for that block. The review shows right-to-left text in the order SQL Server reads it. Check the target and SQL before choosing **Allow once**, which becomes available once the end of the SQL has been on screen. A block with invisible or ambiguous characters can only be copied: SQL Studio neither inserts it in the editor nor runs it from the chat. Agent mode requires **Allow changes for this block only** to run a statement outside the supported read-only subset. Task approval never permits writes. Use **Send preview** after a manual run to share a limited result for a follow-up. Switching providers starts a fresh conversation. Use a database account with the minimum permissions needed for your work.

## Execute scripts

**F5** and **Ctrl+Enter** execute the selection if present, otherwise the whole script. SQL Studio passes statements to the connected database engine. Supported syntax depends on the engine, its version and your permissions. Syntax highlighting is independent of execution.

- On SQL Server, use T-SQL for queries, DML, DDL, stored procedures, transactions, permissions and administrative operations. A standalone `GO` separates batches. `GO 3` repeats the previous batch three times. The editor ignores separators inside strings, quoted identifiers and comments.
- The local sample runs SQLite syntax. SQLCMD scripting commands such as `:r` and `:setvar` are outside the SQL execution engine.
- Each connection has one session. Its tabs share the active database, temporary tables and transaction state. Only one operation runs per connection at a time.
- When a script uses `@variables` it never declares, **Query parameters** asks for a type and a value for each before anything runs. On SQL Server the parser worker lists them per batch, without a connection, and skips `@@` functions, declared variables, procedure and function bodies, table variables, `EXEC` parameter names, strings and comments. On the SQLite sample every `@name` is a parameter. Types come from earlier values in the tab, columns the script creates, literals, `TOP`, `OFFSET` and `LIMIT`, or columns already in the catalog, and default to `nvarchar(4000)`. **Run** checks every value, then the run takes the normal path with the Production guard, history and transaction check. The values travel beside the SQL as typed `SqlParameter` or `SqliteParameter` values, bound only to the batches that use them, so SQL Server receives them through `sp_executesql` and never as SQL text. They stay in memory for the tab until SQL Studio closes and are never written to the query history.
- On a **Production** connection, SQL Studio parses the script with the T-SQL parser before **F5**, **Ctrl+Enter** or **Execute** runs it, without sending it to the server. A script runs at once only when every statement is a `SELECT` without `INTO`, `OPENROWSET`, `OPENQUERY`, `OPENDATASOURCE`, `NEXT VALUE FOR` or a linked server, a `DECLARE`, a `PRINT`, a variable assignment, `SET STATISTICS`, `SET TRANSACTION ISOLATION LEVEL` or an ON/OFF option other than `IMPLICIT_TRANSACTIONS`, `ANSI_DEFAULTS`, `REMOTE_PROC_TRANSACTIONS` and `DISABLE_DEF_CNST_CHK`. Anything else, including a syntax error, opens a confirmation that names the server and database. Only **Run on Production** runs it. **Esc** and **Enter** never do. This check protects your own work and is not a permission boundary. The AI chat keeps its own review.
- On every SQL Server connection, whatever its tag, the T-SQL analysis worker reads the exact batches before they run. An `UPDATE` or `DELETE` without `WHERE` opens **Run without WHERE?**, naming each statement, its line and its table, and a script the parser can't read opens **Run without a check?**. Only **Run anyway** continues. On Production the same batches then go to the Production check, so such a script asks both questions and runs exactly what both checked. Turning the rule off in **Problems** never skips this question. The SQLite sample has neither check.
- After each run on SQL Server, SQL Studio reads `@@TRANCOUNT` on the same session. While a transaction is open, the status bar shows **Open transaction** with the nesting count. Click it to **Commit** (`WHILE @@TRANCOUNT > 0 COMMIT`) or **Roll back** (`IF @@TRANCOUNT > 0 ROLLBACK`). **Disconnect** and **Delete connection** ask the same question first, and quitting offers **Roll back and exit**. Pressing **Esc** twice to close a stuck session lets the server roll back. The SQLite sample always reports no open transaction.
- **Esc** requests cancellation. Pressing it again while cancellation is pending closes the session. Cancelling cannot undo a committed change.
- When a run fails, **Messages** offers **Explain with assistant**. It opens the tab's AI chat with *Explain this error and how to fix it* in the message box and a visible attachment: the error exactly as **Messages** shows it, up to 8 KiB, and the SQL that ran, which is the failing batch when SQL Server names its line, up to 16 KiB and marked when cut. It never includes result rows or other messages. Nothing is sent until you press **Send**, the attachment stays out of the chat archive, and a signed-out provider shows its usual sign-in guidance.
- When SQL Server reports an error outside a stored procedure, **Messages** offers **Go to line**, which puts the cursor on that line of the script. After running a selection, the line counts from the selection's first line. Errors inside a procedure or in dynamic SQL run by `EXEC (…)` or `sp_executesql` count lines of that text and have no such link.
- Click a table or view to preview 100 rows by default. **Query** lets you choose 20, 100 or 1,000 rows. A new preview can cancel a previous automatic preview. User scripts continue running. Editing preview SQL preserves the tab.
- SQL Studio displays the first rows while the rest of a query runs. With **Query → Limit simple SELECT \*** enabled, a standalone SQL Server `SELECT * FROM schema.object` fetches at most 1,001 rows, including one to detect truncation. Turn it off when exact execution of that statement matters. Filters, joins, explicitly bounded queries and multi-statement batches retain their original SQL. Expensive views can still take time to return their first row.
- Use **Connection → Refresh catalog** after schema changes. Drag the pane dividers to resize the workspace.

| Shortcut | Action |
| --- | --- |
| Ctrl+N / Ctrl+O / Ctrl+S | New tab, open a UTF-8 script or save as |
| Ctrl+Tab / Ctrl+W | Next tab or close the current tab |
| Ctrl+Z / Ctrl+Y or Ctrl+Shift+Z | Undo or redo |
| Ctrl+F / Ctrl+H | Find, or find and replace, in the current script |
| Enter or F3 / Shift+Enter or Shift+F3 | Next or previous match while searching |
| Ctrl+G | Go to a line |
| Ctrl+Shift+F | Format the selection, or the whole script |
| Ctrl+Shift+M | Open the Problems panel of the T-SQL analysis |
| Ctrl+/ | Add or remove `-- ` on the current or selected lines |
| Tab / Shift+Tab | Indent or outdent the selected lines |
| Ctrl+Left / Ctrl+Right | Move by word. Add Shift to select |
| Ctrl+Backspace / Ctrl+Delete | Delete the previous or next word |
| F8 / Ctrl+R | Toggle Object Explorer or the results pane |
| Ctrl+Shift+H | Open the query history |
| Ctrl+Shift+P | Open the command palette |
| Ctrl+J | Insert a snippet. Tab and Shift+Tab move between its placeholders |
| Ctrl+K | Ask AI to edit the selection or the current batch, then review the diff |
| Ctrl+Space | Suggest names at the caret |
| Ctrl+L | Display the estimated plan of the selection or the whole script. Nothing runs |
| Ctrl+M | Include the actual plan in this tab's runs, or stop including it |
| Ctrl+Shift+E | Export all rows of the selection or the whole script to CSV, Excel or JSON |
| Ctrl+Shift+A | Open the Live Activity Monitor of the current connection |
| Ctrl+C | Copy selected text, a selected cell or a range of cells |
| F2 / Insert / Delete | While editing rows in the grid: edit a cell, add a row, mark a row for deletion |
| Ctrl+Shift+Enter | Apply the pending grid changes in one transaction |
| Shift+click / Shift+arrows | Select a range of result cells |
| Shift + mouse wheel | Scroll horizontally |

Use the arrows beside **Results** to navigate multiple result sets. **Copy** copies the current table and **CSV** exports only the loaded rows. Both represent nulls as `NULL` and prefix formula-like text with an apostrophe, so a spreadsheet shows the value and never evaluates it. The CSV writer also quotes fields. Copying a single cell keeps its exact value.

**Query → Export all rows…** (**Ctrl+Shift+E**) asks for a format and a file first, then runs the selection or the whole script as an ordinary run, with the **Production** check, the query history and the `@@TRANCOUNT` check, and writes every row of every result set to disk, with no 1,000-row limit. The grid still shows the first rows, and the results bar counts the rows written. **CSV** follows the rules of **Copy** and **CSV** exactly. An **Excel workbook** has one sheet per result set, stores all text as inline strings and never a formula, and keeps numbers as numbers only when Excel can hold every digit. **JSON** writes an array of objects as **Copy JSON** does. Several result sets become `name-2.csv` and so on, which never replace an existing file. The file is written under a hidden temporary name in the chosen folder and moved into place only when the run succeeds; an error or **Esc** deletes it.

### Find, replace and go to a line

**Ctrl+F** opens a bar over the editor that highlights every match and shows its position, such as **3 of 12**. Searches ignore case by default, including accented letters such as Ñ and É. **Aa** matches case and **ab** matches whole words. Selected text on one line becomes the search. **Ctrl+H** adds a replace field. **Replace** changes the selected match and moves to the next one. **Replace all** changes every match as one undo step. **Esc** closes the bar and returns to the editor.

**Ctrl+G** moves the cursor to a line. A number beyond the script goes to its first or last line.

### Format SQL and edit lines

**Edit → Format SQL** (**Ctrl+Shift+F**) lays out the selection, or the whole script, with uppercase keywords, four-space indentation and each clause on its own line. Each batch goes through the T-SQL parser, which never runs it, and `GO` lines stay exactly as written. The result keeps every identifier, literal and number as typed, including `N` prefixes and the case of data type names. Only whitespace and keyword case change. If a batch has a syntax error, the script stays unchanged and the status bar names the first error and its line. The parser drops comments, so batches with comments stay as typed, and so does a batch whose layout would need any other change. The status bar counts both. One **Ctrl+Z** undoes the whole format. Format SQL reads T-SQL only, so the SQLite sample keeps its script as typed.

**Enter** keeps the current line's indentation. **Tab** inserts four spaces, or indents every selected line when the selection spans lines. **Shift+Tab** outdents. **Ctrl+/** comments or uncomments lines as one undo step.

### Sort, filter and summarize results

Click a column header to sort the loaded rows in ascending order, again for descending order and a third time to restore the loaded order. Numbers sort by value, including decimals and negatives, booleans sort false before true and text ignores case. Equal values keep their loaded order and NULLs always go last. Type in **Filter loaded rows** to keep the rows that contain the text in any column, ignoring case. NULL cells never match. The bar shows how many loaded rows match, and **Esc** clears the filter. Each result set keeps its own sort and filter until the next run.

Shift+click or Shift with the arrow keys selects a range. The bar then counts its non-null cells and, for numeric cells, shows the sum, average, minimum and maximum. These are exact for decimals. A sum or average beyond 38 digits shows —.

Sorting, filtering and totals use the loaded rows only, at most 1,000 per set as the **(limit)** indicator shows, and never query the server again. The grid, **Copy**, **CSV** and **Ctrl+C** follow the current sort and filter. **Ctrl+C** on a range copies it with column names. The JSON view, **Send preview** and assistant results always use the rows as loaded.

### Chart results

The **Chart** tab, beside **Results**, **JSON**, **Messages** and **Plan**, draws the current result set as a bar, horizontal bar, line, area, pie or scatter chart. Choose the X column, one or more numeric Y columns and an aggregation for repeated X values: sum, average, count, minimum or maximum, computed exactly in decimals like the range summary. The chart follows the grid's current sort and filter, reads the loaded rows only, at most 1,000, and never queries the server again. NULL and non-numeric values are skipped and counted, a pie above 8 slices groups the smallest as **Other** with a warning, and number and date labels follow the interface language. Hover or click a point for every series' exact value. **Copy chart data** copies the plotted points as a table through the same writer as **Copy**, so formula-like text is neutralized. Colors come from a palette validated for color-vision deficiencies in both themes.

### Analyze T-SQL as you type

About 600 ms after you stop typing, SQL Studio sends the tab's batches to an analysis worker: a separate driver process that parses them with Microsoft's T-SQL parser and has no database connection, so nothing reaches the server. Findings appear as a red, amber or blue bar beside the line, a line under the statement, a count in the status bar and the **Problems** panel (**View → Problems** or **Ctrl+Shift+M**), where a click goes to the line. The rules: `SQL001` `UPDATE` or `DELETE` without `WHERE`, `SQL002` `= NULL` and `<> NULL`, `SQL003` a function or arithmetic on a column in `WHERE` or `ON`, `SQL004` `NOLOCK` and `READUNCOMMITTED`, `SQL005` `SELECT *` in a view, procedure, function or `INSERT … SELECT`, `SQL006` a table without schema, `SQL007` `LIKE` with a leading `%` and `SQL008` `TEXT`, `NTEXT`, `IMAGE` and `SET ROWCOUNT` before DML. A syntax error is one problem at its line. Each rule reports only what the parse tree proves, and the switches at the top of **Problems** turn rules off, saved in `settings.json`. The SQLite sample and scripts over 4 MiB are not analyzed.

### Edit rows in the grid

When a SQL Server result comes from one table with a primary key, or a unique key on NOT NULL columns, and every key column is in it, **Edit rows** appears above the grid. **F2**, **Enter**, a double-click or typing edits a cell, checked against its type. **NULL** sets `NULL`, **Insert** adds a row and **Delete** marks one for deletion. Keys of loaded rows, identity, computed, `rowversion` and generated columns, expressions and shortened values stay read-only, and joins, unions and other databases are not editable. The loaded rows never change: pending values show on top of them, and **Cell**, **Row** and **All** revert. **Changes** shows each statement for review. **Apply** (**Ctrl+Shift+Enter**) sends the changes as values. The driver re-reads the table's metadata with fixed SQL, builds each `UPDATE`, `DELETE` and `INSERT` with bracket-quoted names and a typed parameter for every value, finds each row by its key and the values it loaded, and runs everything in one transaction. A statement that doesn't affect exactly one row rolls everything back and names the row. On Production, **Apply** always asks first. With an open transaction it is refused, so grid changes never join yours. Each apply is recorded in the query history as a readable script. **Refresh** reruns the grid's query only when you click it.

### Query history

Choose **Query → History…** or press **Ctrl+Shift+H** to list the scripts you ran from the editor with **F5**, **Ctrl+Enter** or **Execute**, newest first. Each entry shows the local start time, server, database and duration, with its row counts or the first line of its error. Type to search the SQL, server, database or error. **Open in new tab** inserts the SQL in a new tab and never runs it. **Copy SQL** copies it, **Delete** removes the entry and **Clear all…** asks before removing every entry. Explorer previews, reports, metadata lookups and chat or agent queries are not recorded.

SQL Studio keeps up to 500 entries and 4 MiB of text, and older entries expire first. A script over 256 KiB keeps its beginning and a marker, so it can be copied but not reopened. An entry holds the SQL exactly as it ran, which can include values you typed, but never a password, token or connection string. History stays on this computer and is never sent to an AI provider. It is saved as `query-history-v1.bin` beside the chat archive in `%LOCALAPPDATA%\stescobedo92\SqlStudio\data` on Windows, `~/Library/Application Support/com.stescobedo92.SqlStudio` on macOS and `~/.local/share/sqlstudio` on Linux. The file is encrypted with XChaCha20-Poly1305 using its own random key in the operating system's credential store. If storage is unavailable, **History** warns that changes are in memory only. Turn off **Query → Save query history** to stop recording. Saved entries stay until you delete them.

### Command palette

Press **Ctrl+Shift+P** or choose **View → Command palette…** to search every enabled menu command, with its menu and shortcut, the other tabs of the connection, the snippets, the 50 newest query history entries and, once you type, the objects of the active database. Names that start with the search come first, then names whose words start with its parts, such as `est plan` for **Display estimated plan**, then names that hold its letters in order. Items you chose recently move up within each group until you quit. **Up** and **Down** choose, **Enter** acts and **Esc** closes. A command does exactly what its menu item does, so **Close tab** still asks about unsaved changes and **Execute** still waits for the **Production** confirmation. A table or view opens its preview like a click in Object Explorer, a snippet is inserted at the caret and a history entry opens in a new tab without running.

### Ask AI to edit

**Edit → Ask AI to edit…** (**Ctrl+K**) opens a prompt at the selection or, without one, at the batch around the caret (the whole script on the SQLite sample). Type an instruction such as *Add paging* or *Rewrite as a CTE*. The prompt names the tab's AI provider and model, the lines and size of the SQL and the dialect, and **Show request** displays the exact message. **Include the schema** adds the names and column types of the catalog tables the SQL uses, never a row. Nothing is sent until **Enter**, which goes through the same provider, sign-in check and model as the chat, to a worker without a database connection, with fixed instructions that ask for the complete replacement in one fenced `sql` block. The request holds up to 32 KiB of SQL and 16 KiB of schema, and never results, other tabs, the server or the database name. SQL Studio reads the first `sql` block of the reply and shows a diff of the original and the proposal. **Accept** replaces the SQL as one undo step and marks the tab changed, **Reject** discards it, **Regenerate** asks again and **Copy** copies it. A proposal with characters that would not show as they run, such as a direction override, can only be copied, and the diff names each such character. Nothing runs, and nothing goes to the chat archive.

### Snippets

**Edit → Insert snippet…** (**Ctrl+J**) lists SQL templates with placeholders: `SELECT TOP`, `INSERT`, `UPDATE` and `DELETE` in a transaction that commits only when `@@ROWCOUNT` is right, `MERGE`, `TRY`/`CATCH` with `THROW`, a CTE, `OFFSET`/`FETCH` paging, `CREATE TABLE` with a primary key, `CREATE INDEX`, a temporary table and `DROP TABLE IF EXISTS`. The local sample gets SQLite variants, such as `LIMIT` and `ON CONFLICT`. Snippets also appear in the autocompletion list, by prefix, after the names and keywords that match, and in the command palette. Inserting a snippet only edits the editor and selects its first placeholder: typing replaces it, **Tab** and **Shift+Tab** move between placeholders, and **Enter** on the last one or **Esc** ends the snippet. While the suggestion list is open it keeps **Tab** and **Enter**. **Edit → Save selection as snippet…** saves your own, with a title and a prefix, up to 200 snippets of 64 KiB, as plain JSON in `snippets.json` beside `connections.json`. **Edit** and **Delete** in the picker rename or remove them. Nothing runs until you press **F5**.

### Complete names as you type

Press **Ctrl+Space** in the editor for suggestions at the caret. They also appear after you type `.` following a table name, alias or schema, and while you type a name after `FROM`, `JOIN`, `UPDATE`, `INTO`, `USING`, `APPLY`, `EXEC` or `EXECUTE`, or after a comma in a `FROM` list. Names that start with what you typed come first, then names that contain it. **Up** and **Down** choose, **Enter** or **Tab** inserts and **Esc** closes the list before it stops anything else. With the list closed, Tab and Enter work as usual.

Tables, views and procedures come from the active connection's loaded catalog. After `alias.` or `table.`, SQL Studio reads the `FROM` and `JOIN` clauses of the current batch, including bracketed and quoted names, and lists that object's columns. A name in another database or on a linked server, such as `Archive.dbo.Orders`, gets no column suggestions, and `FROM Archive.dbo.` gets no tables, because the catalog describes only the active database. Keywords and common functions fill in elsewhere. A name that needs quoting is inserted in brackets, or in double quotes on the sample. Accepting a suggestion only inserts text and never runs it.

Columns come from a read-only metadata query with fixed SQL and parameters: `sys.all_columns` on SQL Server, which also covers system views, and `pragma_table_info` on the sample. SQL Studio runs it only while the connection is idle and keeps the result per connection, database and object until **Refresh catalog** or a database change. A script you run during a lookup stops it and starts right after. While the connection is busy, only columns already loaded appear. Column lists stay on this computer.

### Execution plans

Choose **Query → Display estimated plan** or press **Ctrl+L** to see how SQL Server would run the selection, or the whole script, without running it. SQL Studio splits the script at `GO` and parses every batch with the T-SQL parser before it touches the session. A script is refused, with the line in **Messages** and **Go to line**, when a batch does not parse or when any statement changes `SHOWPLAN_ALL`, `SHOWPLAN_TEXT`, `SHOWPLAN_XML`, `STATISTICS XML`, `STATISTICS PROFILE`, `NOEXEC`, `PARSEONLY` or `FMTONLY`, even inside a block or a procedure body. Such a statement could turn the plan mode off, and the batches after it would run. Otherwise SQL Studio turns on `SET SHOWPLAN_XML` in its own command, sends each batch once, ignoring `GO 3` counts, and turns the option off again, also after an error or **Esc**. If it cannot turn it off, it closes the session instead of leaving it in plan mode, and you reconnect. In plan mode SQL Server compiles each statement and returns its plan without executing it, so an estimated plan needs no **Production** confirmation and stays out of the query history. A table that the script creates does not exist yet, so a later statement that uses it can report an error.

Turn on **Query → Include actual plan** (**Ctrl+M**) to receive the plans of a tab's runs. The setting belongs to the tab and its menu item shows a check mark. Such a run is an ordinary run: it executes the script, waits for the **Production** confirmation when one applies, is recorded in the query history and reads `@@TRANCOUNT` afterwards. SQL Studio adds `SET STATISTICS XML ON` before it and `SET STATISTICS XML OFF` after it, and closes the session if that last statement fails. The plans move out of the result sets into the **Plan** tab, with the actual row counts. **Query → I/O and time statistics** adds `SET STATISTICS IO, TIME` around the tab's runs in the same way. Their reports appear in **Messages**.

The **Plan** tab beside **Messages** shows each statement and its operators as indented rows, with the physical and logical operator, the object or index, the estimated rows for all executions, the actual rows of an actual plan, the operator's share of its statement's estimated cost and the estimated subtree cost. Highlighted rows mark implicit conversions, spills to tempdb, joins without a join predicate and estimates that differ from the actual rows by 10× or more. SQL Server's missing index suggestions appear as `CREATE INDEX` text with every name in brackets. **Insert in new tab** opens one for review and never runs it. Scroll with the wheel or the arrow keys. Click a row to select its plan, then use **Copy XML** or **Ctrl+C**, or **Save .sqlplan** to open it in SQL Server Management Studio. SQL Studio reads the XML with a parser that refuses DTDs and external entities. It keeps up to 256 plans per run, 8 MiB per plan and 32 MiB in all. A larger plan shows **plan too large to show**. The SQLite sample has no execution plans, and its **Plan** tab says so.

**Explain** in the **Plan** tab opens the tab's AI chat with *Explain this execution plan and suggest improvements* in the message box and the plan as a visible attachment. Nothing is sent until you press **Send**, and you can edit the question or click the attachment to remove it. The provider receives a text summary of up to 16 KiB, marked when it is cut: statement text, operators, object and index names, estimated rows, costs, warnings and missing index suggestions. Actual row counts and parameter values, including compiled and runtime values, stay out unless you select the sharing option in the task approval. SQL in the reply goes through the usual **Run** review.

**Pin as baseline** in the **Plan** tab keeps the current plan in memory. After another plan, **Compare with baseline** shows both side by side, statement by statement, with operators aligned by their place in the tree and their physical operator. Changed, added and removed operators are marked, estimated and actual rows, cost shares and subtree costs show before → after with the change in percent, and warnings that appeared or went away are named. A summary compares the total estimated cost and, when the runs had **I/O and time statistics** on, the elapsed time and logical reads. Comparing never runs anything, and the baseline is never saved.

### Copy query results as JSON

Select **JSON** beside **Results** to view the loaded rows as an array of objects. Choose **Copy JSON** or press **Ctrl+C** (**⌘C** on Mac) with the JSON pane focused. Scroll with the wheel or arrow keys. Use **Shift + wheel** for long lines. The result-set arrows also work in JSON view.

![SQL Studio showing typed query results and the Copy JSON action](docs/json.png)

SQL numbers, booleans and nulls retain their types. Dates and binary values use their display strings. Repeated column names receive unique suffixes such as `id_2`. Only the current result set is copied. Check the row limit before exporting. JSON previews are limited to 32 MiB.

### Limits

The editor accepts files up to 4 MiB. On SQL Server, editor commands and each batch of an estimated plan have a 60-second timeout. The SQLite sample has no time limit: SQLite's command timeout only bounds waiting for a lock, which its single in-memory connection never does, so a statement runs until it finishes or you press Esc. Database creation allows 180 seconds. The viewer holds up to 32 result sets, 1,000 rows per set and 256 columns, with a shared budget of about four million characters. Large cells are shortened at 8,192 UTF-16 code units or 4,096 binary bytes. Check **Messages** and the **(limit)** indicator. To write every row to a file, use **Query → Export all rows…**, or page through large datasets in SQL.

## Build from source

Install [rustup](https://rustup.rs/), Git, a native compiler and the .NET 10 SDK or newer. rustup installs the compiler version pinned in [rust-toolchain.toml](rust-toolchain.toml). On Windows install Visual Studio C++ Build Tools, the Windows SDK and libclang. On macOS install Xcode with Metal tools and set `MACOSX_DEPLOYMENT_TARGET=14.0`. The [workflow](.github/workflows/release.yml) lists the Ubuntu development packages.

```sh
cargo run --locked
cargo build --release --locked
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
```

[build.rs](build.rs) publishes the [.NET driver](driver/Program.cs) beside the Rust binary. Close running Windows sessions before rebuilding changed driver files. [Cargo.lock](Cargo.lock) and [packages.lock.json](driver/packages.lock.json) pin dependencies. The driver restores packages from nuget.org only, as set in [nuget.config](driver/nuget.config).

### Code map

| Component | Implementation |
| --- | --- |
| Window and layout | [WarpUI entry point](src/main.rs) and [pane metrics](src/ui/mod.rs) |
| Menus and connection dialogs | [Toolbar](src/ui/chrome.rs), [dialogs](src/ui/popup.rs), [input routing](src/actions.rs) and the [command palette](src/palette.rs) with [its matcher](src/fuzzy.rs) |
| Session management | [Saved profiles](src/profiles.rs), [session lifecycle](src/studio/connections.rs), [Production and transaction checks](src/studio/safety.rs) with [the guard's parser](driver/Guard.cs), [query parameters](src/studio/parameters.rs) with [their detection](driver/Variables.cs) and [binding](driver/Parameters.cs), and [driver protocol](src/db.rs) |
| Object Explorer | [Visible tree rows](src/ui/explorer.rs), [catalog reports](src/catalog.rs) and [scripting](driver/Scripting.cs) |
| Git and AI | [Repository](src/repository.rs), [panels](src/ui/side.rs), [actions](src/workbench.rs), [error explanations](src/workbench/explain.rs) and [provider requests](driver/Assistant.cs) |
| Editor | [Text editing and batch parsing](src/editor.rs), [Ask AI to edit](src/studio/ask.rs) with [its prompt, reply and diff](src/aiedit.rs), [snippets](src/snippets.rs) with [their placeholders in the editor](src/studio/snippets.rs), [find and replace](src/studio/find.rs), [Format SQL](src/studio/format.rs) with [its parser](driver/Format.cs), [query tabs](src/ui/query.rs) and [autocompletion](src/completion.rs) |
| T-SQL analysis | [Rules and messages](src/analysis.rs), [the analyzer](driver/Analysis.cs), [the debounced worker](src/studio/analysis.rs), [the run check](src/studio/gate.rs) and [markers and Problems](src/ui/analysis.rs) |
| Grid editing | [Pending changes and statements](src/edit.rs), [the edit flow](src/studio/edit.rs), [the driver's metadata checks and transaction](driver/Edits.cs) and [the edit bar](src/ui/edit.rs) |
| Results | [Grid](src/ui/results.rs), [JSON view](src/json_view.rs) and [CSV export](src/actions/files.rs) |
| Export all rows | [Export runs](src/studio/export.rs), [the dialog](src/ui/export.rs), [the driver's CSV, Excel and JSON writers](driver/Export.cs) and [its export of each result set](driver/ExportRun.cs) |
| Execution plans | [Plan rows, warnings and the assistant summary](src/plan.rs), [plan commands](src/studio/plan.rs), [plan comparison](src/plan/compare.rs) with [its view](src/ui/compare.rs) and [the driver's plan checks and XML reader](driver/Plans.cs) |
| Activity Monitor | [Sessions, blocking chains and kill rules](src/activity.rs), [the monitor tab](src/studio/monitor.rs) with [its view](src/ui/monitor.rs) and [the driver's DMV queries and KILL](driver/Activity.cs) |

### Optional verification

Set `SQLSTUDIO_TEST_SERVER` to a **test** SQL Server instance accessible through integrated authentication. Run `cargo test --locked --all-targets -- --include-ignored`. The integration test uses temporary tables, executes transactions and changes the session database to `tempdb`. It trusts the local certificate for LocalDB only. The optional credential test creates, reads and deletes a temporary entry in the OS credential store. The Git integration test uses your configured Git identity and two temporary local repositories. The provider checks use simulated responses and require no API credentials.

Use `cargo run --locked --features visual-test -- --check-ui` to exercise the window and save sample screenshots under `target/frames`. This requires a graphics backend that supports surface copies, such as Vulkan on the test machine. For Windows use a developer shell with C headers and libclang. With a LocalDB test server, the visual test also checks Windows authentication after taking the screenshots. Set `SQLSTUDIO_TEST_LOCAL_USER` and `SQLSTUDIO_TEST_LOCAL_PASSWORD` only for a disposable local SQL account.

### Releases

[GitHub Actions](.github/workflows/release.yml) builds and tests all four native packages on pull requests and pushes to `master`. On each Mac runner the workflow mounts the DMG, copies the app, ejects the image, verifies the signatures and runs a sample query using the bundled driver. A push of a tag matching the exact [SemVer](https://semver.org/) package version in Cargo.toml, prefixed with `v`, publishes the packages and SHA-256 checksums after all builds pass. Pre-release identifiers produce GitHub prereleases. Notes come from `docs/releases/<tag>.md` when available.

A tag build starts without a build cache. Publishing also requires the [dependency advisory check](deny.toml) to pass, and it attests the provenance of each package. [Dependabot](.github/dependabot.yml) proposes updates for crates, NuGet packages, workflow actions and the pinned Rust toolchain.

### Application icon

The [source SVG](assets/app/sql-studio.svg) uses the same Lucide database symbol and colors as the title bar. To refresh the checked-in assets after changing it, run `npx --package=@tauri-apps/cli@2.13.1 tauri icon assets/app/sql-studio.svg --output target/sql-studio-icons`. Copy `icon.png`, `icon.ico` and `icon.icns` to `assets/app/` with the base name `sql-studio`. Regular builds use these files directly.

[WarpUI](https://github.com/warpdotdev/warp/tree/6d363ca25408de4fd165809ec2acb0e23fea8960/crates/warpui) · [WarpUI license](docs/WarpUI-LICENSE-MIT.txt) · [Lucide icon license](assets/icons/LICENSE)
