---
title: Architecture
description: How SQL Studio is built. A Rust GUI on WarpUI talks to .NET 10 driver processes over line-delimited JSON on private pipes, with one session per connection, a separate parser worker for Format SQL and the Production guard, and ScriptDom, SqlClient and SMO on the driver side.
---

# Architecture

SQL Studio is two programs that work together:

- **The client**, `sql-studio`, written in Rust on [WarpUI](https://github.com/warpdotdev/warp/tree/6d363ca25408de4fd165809ec2acb0e23fea8960/crates/warpui). It draws the window, owns every piece of state the user sees, stores profiles and histories, and decides what may run.
- **The driver**, `SqlBridge`, written in C# for .NET 10. It talks to the database with [Microsoft.Data.SqlClient](https://learn.microsoft.com/sql/connect/ado-net/introduction-microsoft-data-sqlclient-namespace) or Microsoft.Data.Sqlite, parses T-SQL with ScriptDom, scripts objects with SQL Server Management Objects, and calls AI providers.

The client starts driver processes as children and exchanges one JSON object per line with each of them over standard input and output. There are no network ports, no secrets on command lines and no shared files.

## Design goals

- **The client decides; the driver executes.** Consent, limits and the choice of what to run live in the client. The driver refuses requests that do not fit its fixed rules, such as an agent read that is not a single verified `SELECT`.
- **One session per connection.** Each connection has exactly one database session in its own process, so tabs share the database, temporary tables and transaction state, and only one operation runs per connection at a time.
- **Parse before acting.** Format SQL, the Production guard and the estimated plan all parse T-SQL with the same parser that SQL Server tools use, in processes that cannot run anything when they only need to parse.
- **Bounded everything.** Results, messages, plans, histories and AI context have fixed limits, so one large response can never freeze the window. See [Limits](/reference/limits).

## Processes

```text
┌──────────────────────────────── sql-studio (Rust, WarpUI) ───────────────────────────────┐
│  Window, editor, grid, Object Explorer, AI chat and Git panels                           │
│  Profiles (connections.json), preferences, encrypted histories, credential store        │
│                                                                                          │
│   Bridge            Bridge            Bridge                Bridge                       │
└────┬──────────────────┬─────────────────┬─────────────────────┬──────────────────────────┘
     │ JSON lines        │ JSON lines      │ JSON lines          │ JSON lines
     │ stdin / stdout    │                 │                     │
┌────▼───────────┐ ┌─────▼──────────┐ ┌────▼────────────┐ ┌──────▼──────────────┐   ┌──────┐
│ SqlBridge      │ │ SqlBridge      │ │ SqlBridge       │ │ SqlBridge           │   │ git  │
│ connection 1   │ │ connection 2   │ │ parser worker   │ │ assistant worker    │   │ (CLI)│
│ SqlClient ─────┼─► SQL Server     │ │ no database     │ │ no database         │   └──────┘
│ queries, plans,│ │ or Sqlite      │ │ Format SQL,     │ │ sign-in checks,     │
│ agent tasks    │ │ (the sample)   │ │ Production guard│ │ chat without a DB   │
└────────────────┘ └────────────────┘ └─────────────────┘ └─────────┬───────────┘
                                                                    │ HTTPS or a local client
                                                          Ollama · OpenAI · Anthropic
                                                          Codex CLI · Claude Code
```

| Process | Started | Used for |
| --- | --- | --- |
| One **session** driver per connection | When the connection opens. At startup, saved connections reopen in the background, at most three at a time and one Microsoft sign-in at a time. | `connect`, `query`, `catalog`, `members`, `columns`, `script`, `create`, `plan`, `transaction`, `agentquery` and AI database tasks (`task`), which need the session |
| One **parser worker** | The first time it is needed, then kept | `classify` for the Production guard, `format` for **Format SQL** and `variables` for the parameters dialog. It never connects to a database, so nothing it parses can run. |
| **Assistant workers** | Per sign-in check, chat request without a database task, or **Ask AI to edit** request | `account` checks of the official clients, `chat` with a provider when no database task is involved, and `rewrite` for **Ctrl+K**, which uses the same providers with fixed rewrite instructions. It is a different op from the grid's `edit`, which only a database session accepts. A worker never connects to a database. |
| `git` | Per Git operation, with fixed arguments and no shell | The Git panel. See [Work with Git](/git). |

On Windows and Linux, the client runs `dotnet driver/SqlBridge.dll` from the folder of the executable, so the .NET 10 runtime must be installed. On macOS, the app bundle carries a self-contained `Contents/Resources/driver/SqlBridge` with its own .NET runtime, and a Finder launch uses that copy only.

## The protocol

Every request is a single line of JSON. The client wraps the request in an envelope with settings that apply to it:

```json
{"language":"en","progress":true,"limitSimple":true,"actualPlan":false,"statistics":false,"ownerPid":12345,
 "op":"query","batches":[{"text":"SELECT 1;","count":1,"line":1}]}
```

| Envelope field | Meaning |
| --- | --- |
| `language` | `en` or `es`. The driver writes its own messages in this language. |
| `progress` | Send partial replies: the first rows of a query, or live events of an AI request. |
| `limitSimple` | **Query → Limit simple SELECT \*** |
| `actualPlan`, `statistics` | **Include actual plan** and **I/O and time statistics** of the tab. Only editor runs carry them. |
| `ownerPid` | The client's process ID, so Microsoft sign-in on Windows can attach its dialog to the SQL Studio window. |

A batch carries its text, its `GO` repeat count and the editor line where it starts, so the driver can report error lines in editor coordinates.

### Requests

The request types are defined by `Request` in [`src/db.rs`](https://github.com/stescobedo92/SqlStudio/blob/master/src/db.rs) and read by the `Request` record in [`driver/Program.cs`](https://github.com/stescobedo92/SqlStudio/blob/master/driver/Program.cs).

| `op` | Fields | What the driver does |
| --- | --- | --- |
| `connect` | `auth`, `server`, `database`, `user`, `password`, `trust` | Opens the session: SqlClient for `windows`, `sql`, `entra` and `azure`, or an in-memory SQLite database seeded with the sample for `demo`. Returns the databases and objects. |
| `query` | `batches` | Runs each batch `count` times, in order, and stops at the first error. Returns result sets, messages, affected rows, the error line and `@@TRANCOUNT`. |
| `agentquery` | `provider`, `database`, `batches`, `write` | Runs a SQL block approved in the AI chat, read-only unless `write` was approved for that block. |
| `catalog` | `database` | Switches database if needed and lists databases and objects. |
| `members` | `schema`, `name` | Columns, keys, indexes and constraints of an object, for the tree. |
| `columns` | `schema`, `name` | Column names and types for autocompletion, with fixed SQL and parameters. |
| `script` | `schema`, `name`, `action` | Generates a script with SMO (`select`, `create`, `alter`, `drop`, `recreate`, `insert`, `update`, `delete`). Never runs it. |
| `create` | `database` | `CREATE DATABASE` with a quoted name, through `master` on Azure SQL Database. |
| `classify` | `batches` | Parses and reports `readOnly` for the Production guard. Never runs anything. |
| `format` | `batches` | Parses and lays out each batch, or explains why it stays as typed. Never runs anything. |
| `plan` | `batches` | The estimated plan: refuses scripts that touch plan options, then compiles each batch under `SET SHOWPLAN_XML ON`. |
| `transaction` | `action` | `commit` or `rollback` with fixed SQL, for the **Open transaction** badge. |
| `account` | `provider`, `action` | Checks or starts sign-in through Codex CLI or Claude Code. |
| `chat` | `agent`, `provider`, `model`, `key`, `messages`, `context` | A chat request to the provider, without database access. |
| `task` | `database`, `schema`, `name`, `action`, `agent`, `share`, `provider`, `model`, `key`, `messages`, `context` | An AI database task on the session: schema inspection, validation and, for Agent tasks, approved reads. |
| `cancel` | | Cancels the running request. |

### Replies

The driver answers each request with one final JSON line, the `Reply` type. While a query runs, it can send **partial** replies first (`"partial": true`) with the first rows, after 16 rows or 150 ms, or with live AI activity. The client shows them and keeps reading until the final reply.

| Field | Content |
| --- | --- |
| `connected`, `database`, `azure` | Session state after the request |
| `databases`, `objects` | Catalog lists |
| `sets` | Result sets: `columns`, `rows` (strings or `null`), a type marker per cell (`n`, `b`, `s`) and `truncated` |
| `messages` | `PRINT` output and server messages, up to 250 |
| `error`, `errorLine`, `cancelled` | The error text, the editor line of a SQL Server error outside procedures, and whether it was cancelled |
| `affected`, `elapsed` | Rows affected and milliseconds |
| `transactions` | `@@TRANCOUNT` read after `query`, `agentquery`, `transaction` and an estimated `plan` |
| `readOnly` | The answer to `classify` |
| `formatted` | One entry per batch for `format`: the new text, or why it was skipped (`comments` or `tokens`) |
| `plans` | Parsed plans for `plan` and for runs with `actualPlan` |
| `script`, `answer`, `account`, `activity`, `steps` | Generated scripts and AI results |

The driver replaces the SQL password and any API key in error messages with `••••` before replying, and describes errors without stack traces or connection strings.

### Cancellation

The driver reads requests in a loop. A `cancel` line is handled at once, even while a request runs; any other request waits for the previous one. The client writes `cancel` without waiting for the reply, and if a second **Esc** arrives while cancelling, it drops the process, which closes the session.

## Session model

```text
connection (profile) ──owns──► one SqlBridge process ──owns──► one DbConnection
       │                                                            │
       ├── tab 1 ─┐                                                 ├── active database
       ├── tab 2 ─┼── share ────────────────────────────────────────┼── #temp tables
       └── tab 3 ─┘                                                 ├── SET options
                                                                    └── open transaction
```

- The client marks a connection **busy** while a request runs and refuses or defers others. An autocompletion column lookup is the exception: a run cancels it and starts as soon as it returns.
- After every `query`, `agentquery` and `transaction`, the driver reads `@@TRANCOUNT` with a separate fixed command. The client shows the **Open transaction** badge and asks before a disconnect, a deletion or exit.
- An actual plan or statistics run wraps the batches in fixed `SET` statements. If the driver cannot turn an option off again, it closes the session rather than leave it in that mode, and the client sees `connected: false`.
- On a Production connection, an editor run first goes to the parser worker as `classify`. Only a provably read-only script runs at once; any other script waits for **Run on Production**, and exactly the checked batches are sent.
- An editor run whose SQL names an `@variable` first goes to the parser worker as `variables` (the SQLite sample is read in the client). When the dialog confirms values, they travel in the `query` request's `parameters` field, each with its type and the positions of the batches that use it, and the driver binds them to those commands. They are never part of a batch's text.

## ScriptDom in the driver

The driver uses `Microsoft.SqlServer.TransactSql.ScriptDom` with the `TSql170Parser` for five jobs:

| Job | File | How |
| --- | --- | --- |
| Production guard | [`driver/Guard.cs`](https://github.com/stescobedo92/SqlStudio/blob/master/driver/Guard.cs) | Walks every statement and accepts only plain reads. Any parse error means "ask". |
| Format SQL | [`driver/Format.cs`](https://github.com/stescobedo92/SqlStudio/blob/master/driver/Format.cs) | Regenerates each batch with `Sql170ScriptGenerator` and keeps it only if its tokens are unchanged, apart from whitespace and keyword case. Batches with comments stay as typed. |
| Estimated plan check | [`driver/Plans.cs`](https://github.com/stescobedo92/SqlStudio/blob/master/driver/Plans.cs) | Refuses scripts that change `SHOWPLAN_*`, `STATISTICS XML`, `STATISTICS PROFILE`, `NOEXEC`, `PARSEONLY` or `FMTONLY`, even inside a block or procedure body. |
| Agent reads | [`driver/AgentQuery.cs`](https://github.com/stescobedo92/SqlStudio/blob/master/driver/AgentQuery.cs) (`ReadQuery`) | Accepts a single read that names only inspected objects, earlier common table expressions and allowed functions. |
| Query parameters | [`driver/Variables.cs`](https://github.com/stescobedo92/SqlStudio/blob/master/driver/Variables.cs) | Lists the variables each batch uses without declaring them, skipping declarations, procedure bodies, table variables and `EXEC` parameter names, and suggests types from columns the script creates and from literals. [`driver/Parameters.cs`](https://github.com/stescobedo92/SqlStudio/blob/master/driver/Parameters.cs) checks and binds the values. |

Deeply nested SQL can need more stack than a thread pool thread has, so parsing runs on a dedicated thread with a large stack.

## Code map

| Component | Implementation |
| --- | --- |
| Window and layout | [WarpUI entry point](https://github.com/stescobedo92/SqlStudio/blob/master/src/main.rs) and [pane metrics](https://github.com/stescobedo92/SqlStudio/blob/master/src/ui/mod.rs) |
| Menus and connection dialogs | [Toolbar](https://github.com/stescobedo92/SqlStudio/blob/master/src/ui/chrome.rs), [dialogs](https://github.com/stescobedo92/SqlStudio/blob/master/src/ui/popup.rs) and [input routing](https://github.com/stescobedo92/SqlStudio/blob/master/src/actions.rs) |
| Session management | [Saved profiles](https://github.com/stescobedo92/SqlStudio/blob/master/src/profiles.rs), [session lifecycle](https://github.com/stescobedo92/SqlStudio/blob/master/src/studio/connections.rs), [Production and transaction checks](https://github.com/stescobedo92/SqlStudio/blob/master/src/studio/safety.rs) with [the guard's parser](https://github.com/stescobedo92/SqlStudio/blob/master/driver/Guard.cs) and [driver protocol](https://github.com/stescobedo92/SqlStudio/blob/master/src/db.rs) |
| Object Explorer | [Visible tree rows](https://github.com/stescobedo92/SqlStudio/blob/master/src/ui/explorer.rs), [catalog reports](https://github.com/stescobedo92/SqlStudio/blob/master/src/catalog.rs) and [scripting](https://github.com/stescobedo92/SqlStudio/blob/master/driver/Scripting.cs) |
| Git and AI | [Repository](https://github.com/stescobedo92/SqlStudio/blob/master/src/repository.rs), [panels](https://github.com/stescobedo92/SqlStudio/blob/master/src/ui/side.rs), [actions](https://github.com/stescobedo92/SqlStudio/blob/master/src/workbench.rs) and [provider requests](https://github.com/stescobedo92/SqlStudio/blob/master/driver/Assistant.cs) |
| Editor | [Text editing and batch parsing](https://github.com/stescobedo92/SqlStudio/blob/master/src/editor.rs), [find and replace](https://github.com/stescobedo92/SqlStudio/blob/master/src/studio/find.rs), [Format SQL](https://github.com/stescobedo92/SqlStudio/blob/master/src/studio/format.rs) with [its parser](https://github.com/stescobedo92/SqlStudio/blob/master/driver/Format.cs), [query tabs](https://github.com/stescobedo92/SqlStudio/blob/master/src/ui/query.rs) and [autocompletion](https://github.com/stescobedo92/SqlStudio/blob/master/src/completion.rs) |
| Results | [Grid](https://github.com/stescobedo92/SqlStudio/blob/master/src/ui/results.rs), [JSON view](https://github.com/stescobedo92/SqlStudio/blob/master/src/json_view.rs) and [CSV export](https://github.com/stescobedo92/SqlStudio/blob/master/src/actions/files.rs) |
| Execution plans | [Plan rows, warnings and the assistant summary](https://github.com/stescobedo92/SqlStudio/blob/master/src/plan.rs), [plan commands](https://github.com/stescobedo92/SqlStudio/blob/master/src/studio/plan.rs) and [the driver's plan checks and XML reader](https://github.com/stescobedo92/SqlStudio/blob/master/driver/Plans.cs) |

More modules worth knowing:

| File | Role |
| --- | --- |
| `src/lib.rs` | The library crate shared by the app and its tests: `completion`, `db`, `editor`, `fonts`, `grid`, `history`, `plan`, `preferences`, `profiles` |
| `src/studio.rs` | `Studio`, the root view: connections, tabs, runs and their results |
| `src/history.rs`, `src/history/queries.rs` | The encrypted chat and query history archives |
| `src/queries.rs`, `src/ui/history.rs` | The **Query → History…** dialog |
| `src/suggest.rs`, `src/ui/completion.rs` | The suggestion popup and column lookups |
| `src/grid.rs` | Sorting, filtering and exact totals of loaded rows |
| `src/chat.rs`, `src/ui/transcript.rs`, `src/workbench/` | The AI conversation, its reviews and live progress |
| `src/visual.rs` | The optional visual test, behind the `visual-test` feature |
| `driver/Program.cs` | The protocol loop and the session: connect, run, read cells, catalog |
| `driver/Scripting.cs` | Members, columns and SMO scripting |
| `driver/Subscriptions.cs`, `driver/ChatStream.cs` | Codex CLI and Claude Code clients and streamed answers |
| `driver/DatabaseTask.cs`, `TaskProtocol.cs`, `TaskQuery.cs`, `AgentSchema.cs`, `AgentQuery.cs` | AI database tasks: schema tools, validation and approved reads |
| `driver/TaskChecks.cs` | Offline regression checks run by `--check-auth` |
| `driver/Sample.cs` | The SQLite sample: `Customers`, `Products`, `Orders` and the `Sales` view |

## Dependencies

| Side | Main dependencies |
| --- | --- |
| Rust | `warpui` (pinned Git revision), `serde` and `serde_json`, `keyring` (Windows, Apple and Secret Service stores), `chacha20poly1305`, `sha2`, `directories`, `chrono`, `pulldown-cmark`, `unicode-bidi`, `tempfile` |
| .NET | `Microsoft.Data.SqlClient` and its Azure extension, `Microsoft.Data.Sqlite`, `Microsoft.SqlServer.TransactSql.ScriptDom`, `Microsoft.SqlServer.SqlManagementObjects` |

`Cargo.lock` and `driver/packages.lock.json` pin every version, and the driver restores packages from nuget.org only. See [Build from source](/develop/build).
