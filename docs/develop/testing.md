---
title: Testing
description: How to test SQL Studio. Unit tests and driver checks with cargo test, the driver's --check-auth self-checks, the optional SQL Server, credential store and Git integration tests, the visual test, the documentation screenshots and the docs site.
---

# Testing

SQL Studio has four layers of tests. The first two run anywhere with `cargo test` and need no server, account or network. The last two are optional and touch real resources on your machine.

| Layer | Command | Needs |
| --- | --- | --- |
| Unit tests and driver checks | `cargo test --locked --all-targets` | Rust, the .NET 10 SDK and Git (the repository tests build fixture repositories) |
| Driver self-checks | `dotnet target/debug/driver/SqlBridge.dll --check-auth` | The published driver |
| Integration tests | `cargo test --locked --all-targets -- --include-ignored` | A test SQL Server, the OS credential store, Git |
| Visual test | `cargo run --locked --features visual-test -- --check-ui` | A graphics backend that supports surface copies |

## Unit tests

```sh
cargo test --locked --all-targets
```

This builds the app, publishes the driver through `build.rs` and runs every test that is not marked `#[ignore]`:

- **Pure Rust tests** next to the code they test: batch splitting at `GO`, find and replace, Go to line, autocompletion scopes and ranking, sorting, filtering and exact totals of the grid, CSV and JSON output, plan rows and warnings, the plan summary for the assistant, history limits and encryption (with a fixed test key), profile validation, the Git trust review on fixture repositories, and more.
- **Driver tests** that start the real driver published for the tests (`SQL_STUDIO_TEST_DRIVER`) and talk to it over the protocol. They run against the in-memory SQLite sample or the parser alone: the sample has 60 sales, cancelled queries keep the session open, scripts are never executed by **Script as**, Format SQL and the Production guard never run anything, previews quote names, column lookups bind names as parameters, the sample has no plans and always reports no open transaction.

CI runs the same command in release mode on all four platforms, after `cargo build --release --locked`:

```sh
cargo test --release --locked --all-targets
```

Before you open a pull request, also run:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
```

## Driver self-checks with --check-auth

The driver has an offline self-check mode. It needs no database, account or network:

```sh
dotnet target/debug/driver/SqlBridge.dll --check-auth
```

It checks, in order:

| Check | What it proves |
| --- | --- |
| Authentication settings | The connection string of every sign-in method: integrated security for **Windows**, a SQL password for **SQL Server**, interactive Microsoft Entra sign-in with the Azure provider for **Microsoft Entra ID** and **Azure SQL**, and always `Encrypt=Mandatory` without persisted secrets. |
| AI providers | Ollama, OpenAI and Anthropic requests and their streamed answers, against simulated responses. No credentials are used. |
| Database tasks | The agent's schema tools, validation and read rules, on the in-memory sample. |
| Official clients | The protocol with Codex CLI and Claude Code, simulated. |
| Agent reads | Which `SELECT` statements and functions an agent read accepts. |
| Production guard | Read-only scripts pass, and every kind of write, `EXEC`, `BEGIN TRAN`, `SELECT INTO` and syntax error asks. |
| Format SQL | Layout, comment handling and the token check. |
| Column lookups | Names are bound as parameters, never concatenated into SQL. |
| Estimated plan check | Scripts that touch plan options are refused, and comments or strings that only mention them are not. |
| Plan reader and limits | The showplan XML reader, DTD refusal, and the per-plan, total and count limits. |

A failing check ends the process with an exception. The Rust test `published_driver_has_all_authentication_providers` runs this mode, and so does the packaged app's `--check-package`, which then opens the sample through the client and checks that `SELECT COUNT(*) FROM main.Sales;` returns `60`.

## Integration tests

Some tests are marked `#[ignore]` because they use real resources. Run them all with `--include-ignored`, or a subset with `--ignored` and a name filter.

### SQL Server

Point `SQLSTUDIO_TEST_SERVER` at a **test** SQL Server that accepts Windows integrated authentication, such as LocalDB:

::: code-group

```sh [bash]
SQLSTUDIO_TEST_SERVER='(localdb)\MSSQLLocalDB' cargo test --locked --all-targets -- --include-ignored
```

```powershell [PowerShell]
$env:SQLSTUDIO_TEST_SERVER = '(localdb)\MSSQLLocalDB'
cargo test --locked --all-targets -- --include-ignored
```

:::

To run only the SQL Server tests:

```sh
cargo test --locked --all-targets -- --ignored sql_server
```

The tests connect to `master` or `tempdb`, use temporary tables and `#temp` procedures, run and end transactions, and change the session database to `tempdb`. They trust the server certificate only when the server name starts with `(localdb)\`. They cover:

| Test | Checks |
| --- | --- |
| `sql_server_integrated` | Connection, previews, typed values, `GO 3`, transactions, `MERGE`, XML, cancellation, catalog switch, and that agent reads refuse anything but a single `SELECT` |
| `sql_server_reports_error_lines_outside_procedures` | Error lines across batches and selections, and no line inside procedures or dynamic SQL |
| `sql_server_reports_and_ends_open_transactions` | `@@TRANCOUNT` after each run, nested commit, rollback after a cancellation |
| `sql_server_format_never_runs_the_script` | Format SQL leaves no object behind |
| `sql_server_estimated_plan_executes_nothing` | `CREATE TABLE`, dynamic SQL and `USE` do not run under plan mode |
| `sql_server_estimated_plan_refuses_scripts_that_turn_showplan_off` | Refusals with their line numbers |
| `sql_server_showplan_is_off_after_good_and_failed_plans` | Plan mode is always turned off, also after an error or a cancellation |
| `sql_server_estimated_join_has_a_tree_with_costs` | The plan tree, costs and rows |
| `sql_server_actual_plan_returns_rows_and_counts` | Actual plans and I/O statistics stay out of the result sets |
| `sql_server_column_lookup_reads_system_views` | Column lookups through `sys.all_columns` |

::: warning Use a disposable server
Never point `SQLSTUDIO_TEST_SERVER` at a shared or production server. Although the tests only create temporary objects, they run transactions, cancel queries and switch databases.
:::

### Credential store

| Test | What it does |
| --- | --- |
| `native_round_trip_with_reloaded_profile` | Saves, reads and deletes a SQL password for a fictional `.invalid` server in your credential store |
| `reopen_with_native_key_after_restart` | Encrypts a chat archive with a key in the store, reopens it and deletes the key |
| `reopen_query_history_with_native_key_after_restart` | The same for the query history |

Each test uses a unique temporary entry under the service `com.stescobedo92.sqlstudio` and deletes it. On macOS and Linux, the keychain or keyring may ask for permission.

### Git

`commit_and_push_only_the_selected_sql` creates two temporary local repositories, commits only the selected SQL file and pushes it to the other. It uses your global Git identity, so `user.name` and `user.email` must be set.

## Visual test

The visual test drives the real window through scripted scenes and saves a frame of each:

```sh
cargo run --locked --features visual-test -- --check-ui
```

| Detail | Behavior |
| --- | --- |
| Frames | `target/frames/<scene>.png` |
| Profiles | A temporary sandbox: your `connections.json` is neither read nor changed. |
| Preferences | Defaults: English and the light theme. Your `settings.json` is not read. |
| AI | No real provider is called. Account checks report signed out, and replies are simulated. |
| LocalDB | When `SQLSTUDIO_TEST_SERVER` starts with `(localdb)\`, it also connects with Windows authentication through the connect dialog, checks **New Database**, **New Query** on `tempdb`, disconnect, reconnect and reloading saved profiles, then deletes the test profile. |
| SQL login | Set `SQLSTUDIO_TEST_LOCAL_USER` and `SQLSTUDIO_TEST_LOCAL_PASSWORD` to also test SQL Server authentication. Use them only for a disposable local SQL account. |

It needs a graphics backend that supports surface copies. On some Windows GPUs the default backend cannot copy the window surface; select Vulkan, which WarpUI's renderer reads from wgpu's environment variable:

::: code-group

```sh [bash]
WGPU_BACKEND=vulkan cargo run --locked --features visual-test -- --check-ui
```

```powershell [PowerShell]
$env:WGPU_BACKEND = 'vulkan'
cargo run --locked --features visual-test -- --check-ui
```

:::

On Windows, run it from a Visual Studio developer shell with the C headers and libclang available. The `visual-test` feature turns on WarpUI's `integration_tests` feature for this build.

## Documentation screenshots

The pictures on this site come from the real app, rendered by a documentation pass of the visual test:

```sh
cargo run --locked --features visual-test -- --check-ui --docs-screenshots en
```

The pass renders each documentation scene in the chosen language (`en` or `es`) and writes `target/docs-frames/<language>/<scene>.png`. Its scenes use the SQLite sample, a LocalDB session that only creates `#temp` tables, simulated assistant replies and a temporary Git repository. Profiles stay in the visual test's sandbox, and the database list shows only the databases of a fresh LocalDB instance, so nothing from the machine that takes the pictures appears in them. A windowed app exits with code 0 either way, so a failed pass leaves its reason in `target/docs-frames/<language>.error.txt`.

[`docs/scripts/screenshots.py`](https://github.com/stescobedo92/SqlStudio/blob/master/docs/scripts/screenshots.py) runs the whole process on Windows:

```powershell
python -I docs/scripts/screenshots.py            # English and Spanish
python -I docs/scripts/screenshots.py --lang es  # one language
python -I docs/scripts/screenshots.py --skip-run # only convert existing frames
```

For each language, it runs the pass inside the Visual Studio developer environment with `WGPU_BACKEND=vulkan` and `SQLSTUDIO_TEST_SERVER=(localdb)\MSSQLLocalDB`, checks that every scene of its manifest was rendered in this run, crops the scenes that need it, saves each image as a lossless, optimized PNG so every color is the app's own, and writes `docs/public/screenshots/<language>/<scene>.png`. It fails if all screenshots together exceed 30 MiB. `--only scene1,scene2` writes only those scenes and leaves the other images as they are.

| Requirement | Notes |
| --- | --- |
| Rust and the .NET SDK | As for any build |
| Visual Studio C++ tools with the x64 LLVM component | The script finds `vcvars64.bat` and libclang with `vswhere`. Override them with `VCVARS64` and `LIBCLANG_PATH`. |
| SQL Server Express LocalDB | For the scenes that need SQL Server |
| Git | For the Git panel scenes |
| Pillow | For the conversion, in the Python that runs the script |

## Run the documentation site locally

The site is a [VitePress](https://vitepress.dev/) project in `docs/`:

```sh
cd docs
npm ci
npm run docs:dev
```

`docs:dev` serves the site with live reload and prints its local address. The site's base path is `/SqlStudio/`. `npm run docs:build` builds the static site into `docs/.vitepress/dist`, and `npm run docs:preview` serves that build. A GitHub Actions workflow builds and deploys the site to GitHub Pages on pushes to `master` that change `docs/`.

English pages live at `docs/<path>.md` and their Spanish versions at `docs/es/<path>.md`, with the same relative path, so the language switch lands on the same page.
