---
title: Security and privacy model
description: A reference of what SQL Studio stores and where, how it protects connections and credentials, what reaches AI providers, the confirmations before SQL runs, Git trust, export neutralization and how releases are built and verified.
---

# Security and privacy model

This page describes the protections SQL Studio implements, as the code does them. Each section states the mechanism and its limits. Some protections guard your own work against mistakes and are not security boundaries; the page says so where it applies.

::: tip The most important control is yours
SQL Studio runs SQL with your database account. SQL Server's permissions decide what that account can read and change, whatever SQL Studio does. Use an account with the minimum permissions for your work, especially for AI tasks and Production.
:::

## At a glance

| Area | Protection |
| --- | --- |
| Saved connections | Profiles without secrets; SQL passwords in the operating system's credential store, bound to their destination |
| Histories | Chat and query histories encrypted with XChaCha20-Poly1305, keys in the credential store |
| Connections | Encryption required; certificates validated unless you trust one for a SQL or Windows sign-in; secrets passed over a private pipe and removed from errors |
| AI | Results local by default; every run reviewed; agent reads validated; task limits |
| Running SQL | Production guard, a question before `UPDATE` or `DELETE` without `WHERE`, open-transaction tracking, estimated plans that never run, plan comparison that never runs |
| Grid editing | Parameterized statements, one transaction, exactly one row each, optimistic checks, Production confirmation |
| Schema compare | Fixed catalog queries with names as parameters; the sync script only opens in a tab and never runs; drops and data loss commented out until you include them |
| Ending sessions | Two confirmations on Production; never SQL Studio's own or a system session; `KILL` built only from a checked whole number |
| Git | Trust prompt before repository-defined programs; no submodules; no fetching while looking |
| Exports | Formula-like cells neutralized in **Copy**, **CSV**, **Copy chart data** and **Export all rows**; Excel text never a formula; files written to a hidden temporary file and moved into place only on success |
| Releases | SHA-256 checksums, build provenance attestations, pinned toolchain, no build caches for tags, advisory gate |

## Local storage

### Connection profiles

SQL Studio remembers each successful connection in a local `connections.json` file. It holds the server, database, account name, sign-in method, environment tag and connection options. It never holds a password or a Microsoft Entra token. See [Files and storage](/reference/files) for its location.

### SQL passwords

With **Remember password** (checked by default for SQL Server authentication), the password goes to the operating system's credential store: Windows Credential Manager, macOS Keychain or a Linux Secret Service provider. The entry's name is a SHA-256 hash of the server, database, user name and the **Trust server certificate** setting. Editing `connections.json` therefore cannot redirect a saved password to another server, or to the same server with certificate validation turned off.

If you clear **Remember password**, or the credential store is unavailable, SQL Studio asks for the password when it reconnects. **Delete connection…** removes the saved password with the profile. Microsoft sign-in services may keep their own session state for Entra ID, outside SQL Studio.

### Settings

`settings.json` holds interface preferences only: language, theme, preview rows, **Limit simple SELECT \***, **Save query history** and the analysis rules you turned off.

### Encrypted histories

| | Chat history | Query history |
| --- | --- | --- |
| File | `chat-history-v1.bin` | `query-history-v1.bin` |
| Content | Completed questions and answers | Scripts you ran from the editor, with time, server, database, duration and outcome |
| Never stored | SQL and plan attachments, grids, Activity, approvals, credentials, API settings | Passwords, tokens, connection strings, parameter values |
| Limits | 50 chats, 8 MiB | 500 entries, 4 MiB |
| Details | [Privacy](/ai/privacy#the-encrypted-chat-history) | [Query history](/run/history) |

Both use the same scheme with separate keys:

- **XChaCha20-Poly1305**, an authenticated cipher, with a random key generated on first use and kept in the operating system's credential store.
- A fresh random nonce for every write, a temporary file and an atomic replace, under a lock shared by all SQL Studio windows.
- SQL Studio refuses to overwrite a file it cannot authenticate, and never replaces the key of an existing archive. If the key is missing or the store is locked, the history works in memory and says so in red until storage is available.

The query history is never sent to an AI provider. Turn it off with **Query → Save query history**.

### API keys

A key typed in the AI **Settings** dialog stays in memory until you quit. It is never written to disk. The alternative is the `OPENAI_API_KEY` or `ANTHROPIC_API_KEY` environment variable.

## Connections

### Encryption and certificates

Every SQL Server and Azure SQL connection requires encryption (`Encrypt=Mandatory`), and SQL Server's certificate is validated by default. **Trust server certificate** skips validation, and it is honoured only for Windows and SQL Server sign-ins, for a known test instance. Microsoft Entra ID and Azure SQL connections always validate the certificate, whatever the checkbox says. Connection pooling is off and the driver does not keep the password in the connection's properties (`Persist Security Info=False`).

### How secrets travel

The user interface talks to a separate .NET driver process, one per session, over private pipes: no network port and no command-line arguments carry secrets. SQL Studio passes the SQL password through that pipe and clears the password field when you submit the form.

### Errors

Error messages show the provider's error code and message, without a stack trace or a connection string. If an error happens to contain the password or the API key of the request, SQL Studio replaces it with `••••`. Messages from the AI subscription clients are never shown, because they could contain account details. Git errors that contain a URL or an `@` are replaced with a generic message.

### Microsoft sign-in on Windows

Interactive Entra sign-in on Windows uses Web Account Manager with the SQL Studio window as its parent, so the prompt belongs to the app you are using.

## AI providers

What each provider receives is described line by line in [Privacy](/ai/privacy). In short:

- **Results stay local by default.** Without a sharing option, the model sees schema, SQL, column names, diagnostics and a rough row count (none, one, several or limit), never row values or exact counts.
- **Sharing is explicit and bounded**: up to 5 rows × 6 columns per result, values shortened at 96 characters, chosen per task or per run.
- **Plans** are sent as a text summary of up to 16 KiB, never as XML, with actual row counts and parameter values withheld unless you share.
- **Subscription clients run with their tools off**: in a temporary folder, without shell, file, web, plugin or hook tools, and without `OPENAI_*` or `ANTHROPIC_*` variables, so no API key is billed by accident. SQL Studio never reads the clients' credentials and never falls back to an API key.
- **Ollama** requests go to `127.0.0.1:11434`, to whatever process listens there. On a shared computer, start Ollama under your own account first.
- **Ask AI in the editor** (**Ctrl+K**) sends only when you press **Enter** in its prompt, which shows the exact request first: your instruction, the dialect, the selected SQL or the batch around the caret (up to 32 KiB) and, only when you include it, the names and column types of the catalog tables the SQL uses (up to 16 KiB). It goes through the tab's provider with the same sign-in check, to a worker without a database connection. The reply is untrusted text: SQL Studio reads the first fenced `sql` block, up to 128,000 characters of reply and 64 KiB of SQL, and shows it as a diff. **Accept** only replaces editor text, as one undo step, and only when every character shows as it would run; otherwise the proposal can only be copied. Nothing runs, and nothing is written to the chat archive. See [Ask AI to edit](/editor/ask-ai).

### Approvals

| Approval | What it allows | Safeguards |
| --- | --- | --- |
| **Allow this task?** → **Use schema** | Schema lookups and validation of proposed SQL. | No rows are read. |
| **Allow this task?** → **Allow reads** | Up to 8 verified read attempts and 12 model calls in 10 minutes, for this task only. | Never writes. The model can request steps but cannot approve them. |
| **Allow this query?** → **Allow once** | One run of one SQL block, on this session and database. | Disabled until the end of the SQL has been on screen (**Scroll to the end to allow.**). **Enter** never chooses it. |
| **Allow changes for this block only** | That block may change data, once. | Only in Agent mode, only in the block review, never from a task approval. |

The review shows the SQL exactly as SQL Server will read it: right-to-left text stays in its logical order and each line wraps by its displayed width. A block with invisible or ambiguous characters (zero-width characters, direction overrides, a lone carriage return, unusual spaces, stacked marks and similar) loses **Run** and **Insert**. See [Characters that block running](/ai/ask#characters-that-block-running).

### The agent read validator

Before an agent read reaches the server, SQL Studio parses it with the T-SQL parser and accepts only a single `SELECT` without `INTO` over inspected, schema-qualified tables and views of the current database, with read-only common table expressions, plain joins and derived tables, no hints, no variables, no external or cross-database sources, and functions from an allow-list of aggregate, window, string, date, math, conversion, logic and JSON functions. Metadata, security and session functions, and calls to external models or services, are refused by name. SQL Server then binds the statement with `sp_describe_first_result_set` without running it. On the SQLite sample, SQLite's authorizer allows only reads of `main` tables and refuses file and extension functions. See [Agent tasks](/ai/agent#what-an-agent-read-may-reference-or-call).

A failure while returning rows reaches the model as a generic message unless you share results, because such an error can depend on a value.

### Rendered answers

The chat renders Markdown text, code blocks and tables. It never loads images, never opens links and never renders HTML.

## Running SQL

### Production guard

On a connection tagged **Production**, SQL Studio parses a script with the T-SQL parser before **F5**, **Ctrl+Enter** or **Execute** runs it, without sending it to the server. A script runs at once only when every statement is provably read-only: a `SELECT` without `INTO`, `OPENROWSET`, `OPENQUERY`, `OPENDATASOURCE`, `NEXT VALUE FOR` or a linked server, a `DECLARE`, a `PRINT`, a variable assignment, `SET STATISTICS`, `SET TRANSACTION ISOLATION LEVEL`, or an ON/OFF option other than `IMPLICIT_TRANSACTIONS`, `ANSI_DEFAULTS`, `REMOTE_PROC_TRANSACTIONS` and `DISABLE_DEF_CNST_CHK`. Anything else, including a syntax error, opens **Run on Production?** with the server and database. Only **Run on Production** runs it; **Esc** and **Enter** never do. The confirmed run executes exactly the checked batches, not whatever the editor holds by then.

::: warning Not a permission boundary
The guard protects your own work from mistakes. It is not a security boundary: SQL Server permissions are. The AI chat keeps its own review, and **New Database** has its own dialog.
:::

See [Production guard](/run/production).

### UPDATE or DELETE without WHERE

On every SQL Server and Azure SQL connection, whatever its tag, an editor run first goes to an analysis worker: a separate driver process that parses with the T-SQL parser and has no database connection. If the exact batches about to run hold an `UPDATE` or `DELETE` without `WHERE`, or if the worker can't read them, SQL Studio asks **Run without WHERE?** or **Run without a check?** before anything runs. Only **Run anyway** continues, and the run then goes to the Production guard unchanged, so a Production run with such a statement asks both questions and executes exactly the batches both saw. Turning the rule off in the **Problems** panel never turns this question off. See [the no-WHERE check](/run/production#update-or-delete-without-where).

The same worker analyzes the editor's text as you type. It only parses: nothing it reads reaches the server. See [T-SQL analysis](/editor/analysis).

### Editing rows in the grid

Grid edits stay in SQL Studio until you choose **Apply**. Then:

- The app sends the changes as values, never as SQL. The driver re-reads the table's columns and key with fixed metadata SQL and parameters, refuses any change that doesn't match them, and builds each statement itself.
- Every value is a typed parameter. Names are bracket-quoted with `]` doubled. Each `UPDATE` and `DELETE` finds its row by the key and the values it had when it loaded, `NULL`-safe.
- All changes run in one transaction. A statement that doesn't affect exactly one row, an error or **Esc** rolls everything back.
- On a **Production** connection, **Apply** always asks **Apply changes on Production?**. With an open transaction on the session, **Apply** is refused: grid changes never join your transaction.
- The apply is recorded in the encrypted query history as a readable script with its parameter values.

Which results are editable, and why, is described in [Edit data in the grid](/run/edit-data#which-results-you-can-edit).

### Query parameters {#query-parameters}

When a script uses `@variables` that it never declares, SQL Studio asks for their types and values before it runs anything. On SQL Server the parser worker lists them without a database connection. **Run** checks every value against its type, and the driver checks them again before the first batch, so a value that does not fit stops the whole run before anything executes.

The values travel to the driver beside the SQL, never inside it. The driver adds each one as a typed parameter to the command of each batch that uses it: a `SqlParameter`, which SqlClient sends through `sp_executesql`, or a `SqliteParameter` on the sample. A value such as `'; DROP TABLE x; --` is data, never SQL. Only the run that the dialog confirmed gets the values: exactly the same batches on the same tab, which the Production guard hands over unchanged. Any other query drops them.

The run gate and the Production guard read the SQL text alone, so parameters never change what asks first or what counts as read-only. Only the run that passes both gets the values: same tab, same batches, byte for byte. Cancel either question and the values of that run are dropped. A grid **Refresh** asks for them again. Values stay in memory for the tab until SQL Studio closes. They are never written to disk, never kept in the query history and never sent to an AI provider. See [Query parameters](/run/parameters).

### Transactions

After each run on SQL Server, SQL Studio reads `@@TRANCOUNT` on the same session. While a transaction is open, the status bar shows **Open transaction**, and **Commit** and **Roll back** run fixed statements (`WHILE @@TRANCOUNT > 0 COMMIT;` and `IF @@TRANCOUNT > 0 ROLLBACK;`). **Disconnect** and **Delete connection…** ask first, and quitting offers **Roll back and exit**. See [Transactions](/run/transactions).

### Plans and statistics

- An **estimated plan** (**Ctrl+L**) never runs your SQL. SQL Studio parses every batch first and refuses a script that changes `SHOWPLAN_ALL`, `SHOWPLAN_TEXT`, `SHOWPLAN_XML`, `STATISTICS XML`, `STATISTICS PROFILE`, `NOEXEC`, `PARSEONLY` or `FMTONLY`, anywhere. It turns `SHOWPLAN_XML` on and off in its own commands, also after an error or **Esc**, and closes the session if it cannot turn it off. See [Execution plans](/performance/plans#why-an-estimated-plan-runs-nothing).
- **Actual plans** and **I/O and time statistics** wrap a normal run in fixed `SET` statements and close the session if they cannot be turned off.
- Plan XML is read with a parser that refuses DTDs and external entities, within size limits (8 MiB per plan, 32 MiB per run).
- **Compare with baseline** works on plans already in memory and sends nothing. The baseline is kept in memory only, without its XML, and never saved. See [Compare plans](/performance/compare-plans).

### Ending sessions {#ending-sessions}

The [Live Activity Monitor](/explore/activity-monitor) reads sessions with fixed, read-only DMV queries with parameters, never holds a transaction, and never lists SQL Studio's own session. Its refreshes run only while its tab is on screen and make way for your own queries. **Kill session…** is the one action that changes anything:

- It asks first, naming the session id, login, host, program, database, status and open transactions. On a **Production** connection it asks a second time, with the Production badge, the server and the database.
- It refuses SQL Studio's own session and system sessions (id 50 or lower, or not a user process), in the app and again in the driver.
- `KILL` cannot take a parameter, so it is the only statement SQL Studio builds from a value. The driver builds it only from a JSON number holding a whole number from 51 to 32,767, and refuses text, fractions and exponents. Before `KILL`, it checks with parameters that the session is still a user session with the login and login time you confirmed, so a session id a new connection reused is never ended.

### Things that never run by themselves

- A table preview runs only the `SELECT` SQL Studio generated, never your selection.
- Clicking a stored procedure opens an `EXEC` line for review.
- **Script Table as** and **Script View as** produce text, with `WHERE 1 = 0` on generated `UPDATE` and `DELETE` templates.
- A suggested missing index opens in a new tab as text.
- Accepting an autocompletion suggestion only inserts text.
- Opening an entry from the query history or a chat from the chat history never runs it.
- Typing in the grid never writes: grid changes run only when you choose **Apply**, and **Refresh** reruns the grid's query only when you click it.
- A chart reads only the rows the grid already loaded and never queries the server.
- **Compare schemas** reads both sides with fixed `SELECT` queries on the catalog views. The database and schema names travel as parameters, never as SQL text, and a connection that is busy or has an open transaction is not read.
- The schema **sync script** opens as text in a new tab of the target connection and never runs by itself. `DROP TABLE`, `DROP COLUMN`, narrowing type changes and every other drop are commented out, with a warning for each change that can lose data, unless you tick **Include drops and changes that lose data**. When you run the script, it goes through the T-SQL analysis and the Production guard like any other script. See [Compare schemas](/explore/schema-compare).
- **Open SQL in new tab** in the Live Activity Monitor inserts a session's SQL as text.

## Git trust {#git-trust}

A repository can make Git run programs through its own settings and hooks. Before Git uses a repository SQL Studio did not create, SQL Studio reads its local settings and lists its hooks folder, which runs nothing, and asks **Trust this repository?** when it finds:

- a local setting outside a list of descriptive ones (such as `core.hooksPath`, `core.fsmonitor`, `filter.*`, `alias.*` or `include.path`),
- a hook that is not a `.sample` file,
- a partial clone, whose missing objects Git would fetch from a server the repository chose, or
- an `origin` that pushes to a folder on this computer, whose hooks would run on a push.

Trust lasts until you quit. Repositories cloned or created in SQL Studio need no question. Independently of trust:

- Git never enters submodules for SQL Studio.
- Reading a repository never fetches missing objects and never starts file-monitor programs.
- Clone and **Connect remote** accept only HTTPS URLs without credentials. Git handles authentication through your credential helper, and terminal prompts are disabled.
- Pull is fast-forward only, and **Push** names every destination by host, without credentials.

See [Work with Git](/git).

## Exports

**Copy** (tab-separated) and **CSV** neutralize formula-like text. When a cell, ignoring leading spaces and quotes, starts with `=`, `+`, `-` or `@` and is not a number, SQL Studio prefixes it with an apostrophe, so a spreadsheet shows the text and never evaluates it. Column names get the same treatment. The CSV writer quotes every field and doubles embedded quotes, and **Copy** replaces tabs and line breaks inside a value with spaces. Both write nulls as `NULL`. Copying a single cell keeps its exact value. **Copy chart data** writes the chart's points through the same table writer, with the same protection.

| Cell value | **Copy** | **CSV** field |
| --- | --- | --- |
| `=HYPERLINK("http://example.com")` | `'=HYPERLINK("http://example.com")` | `"'=HYPERLINK(""http://example.com"")"` |
| `"=1+1"` | `'"=1+1"` | `"'""=1+1"""` |
| `@SUM(A1:A2)` | `'@SUM(A1:A2)` | `"'@SUM(A1:A2)"` |
| `-42` | `-42` (a number, unchanged) | `"-42"` |

### Export all rows {#export-all-rows}

**Query → Export all rows…** is an ordinary run: it goes through the run gate and the Production guard, is recorded in the query history and reads `@@TRANCOUNT` afterwards, and unsent grid changes refuse it. The export is bound to the exact batches you chose it for, which are the batches both checks hand on, and dismissing either question drops it, so no other run writes to its file. The file holds only the columns the query returns, never the hidden key columns read for grid editing.

- **CSV** follows the rules of **Copy** and **CSV** above. A shared test vector checks that the driver's writer and the app's produce exactly the same bytes for the same cells.
- **Excel workbooks** store every text value as an inline string and contain no formulas, so nothing in a cell is ever evaluated. Numbers that Excel cannot hold exactly stay text.
- **JSON** escapes every string.
- The file is written to a hidden temporary file in the folder you chose and moved into place only when the whole run succeeds. The save dialog asks before replacing an existing file. Further files, such as `Orders-2.csv`, never replace one. An error or a cancellation deletes the temporary files.

See [Results, JSON and messages](/run/results) and [Export all rows](/run/export).

## Release provenance

Packages are built and published by the repository's GitHub Actions workflow.

| Measure | What it gives you |
| --- | --- |
| `SHA256SUMS` on each release | Check that your download matches the published file. |
| Build provenance attestation (releases after v0.6.1) | Check that this repository's workflow built the file, from which commit. |
| Pinned toolchain | Local builds, CI and releases use the Rust version pinned in `rust-toolchain.toml`. Dependabot proposes upgrades as reviewed changes. |
| No build caches for tags | A tagged release is compiled from its sources alone. Earlier builds never supply its objects, crates or NuGet packages. |
| Advisory gate | Publishing requires `cargo deny check advisories` to pass: a known vulnerability in a Rust dependency blocks a release. |
| Locked dependencies | `Cargo.lock` and `packages.lock.json` pin dependencies, and the driver restores NuGet packages from nuget.org only. Workflow actions are pinned to commit hashes. |

Verify a download:

```sh
# Linux: check every file you downloaded against SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS

# macOS
shasum -a 256 sql-studio-v1.0.0-macos-arm64.dmg

# Any platform with the GitHub CLI
gh attestation verify sql-studio-v1.0.0-windows-x64.zip --repo stescobedo92/SqlStudio
```

```powershell
# Windows PowerShell
Get-FileHash .\sql-studio-v1.0.0-windows-x64.zip -Algorithm SHA256
```

Compare the digest with the matching line in `SHA256SUMS`.

::: info Signatures
Windows packages carry no publisher signature. macOS packages have an ad hoc signature without an Apple Developer ID or notarization, so Gatekeeper may warn on first launch. See [Install](/guide/install).
:::

## Limits of these protections

- The Production guard and the AI reviews protect against mistakes, not against someone with your database account.
- A model can infer a little from rough row counts and from your schema even without shared values. See [Privacy](/ai/privacy#what-the-model-can-still-infer).
- Questions and answers in the chat history, and SQL in the query history, can contain sensitive values, even though both files are encrypted.
- Anyone who can use your unlocked operating system account can usually use its credential store too.
- SQL Studio cannot tell Ollama from another program on port 11434.

## Report a problem

Report issues at [github.com/stescobedo92/SqlStudio/issues](https://github.com/stescobedo92/SqlStudio/issues). Remove passwords, server names and other identifying information from logs and screenshots before you share them.

## Next steps

- [Privacy](/ai/privacy): what each AI provider receives.
- [Production guard](/run/production) and [Transactions](/run/transactions).
- [Files and storage](/reference/files): where each file lives.
