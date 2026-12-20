---
title: FAQ and troubleshooting
description: Answers to common questions and problems with SQL Studio, from installation, the macOS first launch and Linux fonts to sign-in and certificate errors, AI providers, Ollama, Git trust, the Production guard, plans on SQLite and resetting settings.
---

# FAQ and troubleshooting

Find your question in the list below. Each answer says what you see, why it happens and what to do. If your problem is not here, [open an issue](https://github.com/stescobedo92/SqlStudio/issues) and remove identifying information, such as server names and accounts, from any message you paste.

## Installing and starting

### SQL Studio does not start on Windows or Linux and mentions .NET

The Windows and Linux packages need the [.NET 10 runtime](https://dotnet.microsoft.com/download/dotnet/10.0) or a newer major version. Install it and start SQL Studio again. When the runtime is missing, connecting fails with **Could not start .NET 10 or later**, and a running session can end with **The driver stopped. Check your .NET installation.**

The macOS packages include .NET and the database driver, so they need nothing else.

### "Missing database driver at …"

The `driver` folder must stay beside the executable (`sql-studio.exe` or `sql-studio`). Extract the **full** archive and keep its folders together. On macOS, **Missing bundled database driver. Reinstall SQL Studio.** means the app bundle is incomplete: copy it again from the disk image.

### How do I check that my download is genuine?

Compare the SHA-256 digest of the file with the matching line of `SHA256SUMS` on the same release. Releases after v0.6.1 also carry a build provenance attestation that you can check with the [GitHub CLI](https://cli.github.com/):

```sh
gh attestation verify sql-studio-v0.7.1-windows-x64.zip --repo stescobedo92/SqlStudio
```

See [Releases](/develop/releases#verify-a-download). Windows packages do not carry a publisher signature.

### macOS says Apple could not verify SQL Studio

SQL Studio for macOS has an ad hoc signature, without an Apple Developer ID signature or notarization, so Gatekeeper may say that Apple could not verify the app.

1. Check the digest of the disk image first. If you saved it in Downloads:

   ```sh
   shasum -a 256 ~/Downloads/sql-studio-v*-macos-*.dmg
   ```

   Compare it with `SHA256SUMS` on the release page.
2. Drag **SQL Studio** to **Applications**, eject the disk image and try to open the installed copy.
3. After the alert, dismiss it and go straight to **System Settings → Privacy & Security → Security**. Choose **Open** next to SQL Studio, then **Open Anyway**. Some macOS versions show **Open Anyway** directly. [Apple documents this exception](https://support.apple.com/guide/mac-help/mh40616/mac) and its window of about one hour after a launch attempt.

If the button is missing on a managed Mac, ask your administrator whether exceptions are allowed. **Stop** if the digest differs, if macOS says the app is damaged or that it will harm your computer. [Apple describes the different alerts](https://support.apple.com/en-us/102445).

### Which Mac download do I need?

Open **Apple menu → About This Mac**. An Apple chip (M1 or later) needs `macos-arm64.dmg`; an Intel processor needs `macos-x64.dmg`. Both require macOS 14 or later.

### On Linux, SQL Studio fails to start because of fonts

SQL Studio uses `fc-list` from fontconfig to find fonts, and needs a monospace font from this list: Consolas, Menlo, DejaVu Sans Mono, Liberation Mono, Noto Sans Mono or Courier New. For the interface it prefers Segoe UI, Helvetica Neue, Noto Sans, Liberation Sans, Ubuntu, DejaVu Sans or Arial, and falls back to the monospace font.

When it finds none, SQL Studio exits and, started from a terminal, prints *Install one of these fonts on the system:* with the list, or *SQL Studio needs fontconfig (fc-list).* It writes them in the language of your saved settings, or in English and Spanish before you change any setting.

On Ubuntu 24.04, which the Linux build targets:

```sh
sudo apt install fontconfig fonts-dejavu-core
```

Run `./sql-studio` from a graphical desktop session.

### How do I add SQL Studio to the Linux application menu?

Keep the extracted folder in a permanent place and run the commands from the [README](https://github.com/stescobedo92/SqlStudio#linux-application-menu) inside it. They link `sql-studio` into `~/.local/bin` and install the `.desktop` file and icon. If you move the folder later, update the link.

## Connecting

### Sign-in fails. Where is the real error?

The connect dialog shows the first line of the error in red. Click **Details** to read the whole driver message, scroll it with the arrow keys, and **Copy error** to copy it. Remove identifying information before you share it.

| Message contains | Likely cause | What to do |
| --- | --- | --- |
| `Login failed for user` | Wrong login or password, or the instance does not allow SQL authentication | Check the credentials. For **SQL Server** sign-in, the instance must allow SQL Server authentication. |
| `network-related or instance-specific error` | Wrong server name, the server is not reachable, or a firewall blocks it | Check the name, `server\instance` and the network path. For Azure SQL, your client must be able to reach the SQL endpoint. |
| `certificate` | The server's TLS certificate is not trusted by this computer | See the next question. |
| Kerberos or SSPI errors on Linux or macOS | **Windows** sign-in needs [Kerberos configuration](https://learn.microsoft.com/en-us/sql/connect/ado-net/sql/authentication-sql-server) and a valid ticket outside Windows | Get a ticket, or use another sign-in method. |
| `Cannot open database` | The login has no access to the database you typed | Leave **Database** empty to use the login's default, or ask for access. |

With the interface in Spanish, messages from the database client can appear in Spanish.

### What does "Trust server certificate" do, and when should I use it?

SQL Studio requests encrypted connections and validates the server's certificate by default. When the certificate is self-signed or issued by an authority this computer does not trust, the connection fails with a certificate error. **Trust server certificate** skips that validation.

Use it only for a known test instance, such as a local container. For a real server, install a certificate that your computers trust and whose name matches the server name you connect to. Microsoft Entra ID and Azure SQL connections always validate the certificate: the option is not offered for them.

### Microsoft Entra sign-in does not appear

On Windows, SQL Studio uses Web Account Manager, with the SQL Studio window as the owner of the sign-in dialog. If you see **No SQL Studio window is available for Microsoft sign-in. Try again from the app.**, make sure the SQL Studio window is open and connect again. On macOS and Linux, follow the browser prompt. The connection waits up to 120 seconds for sign-in and MFA. Microsoft's sign-in components may keep their own session, so you might not be asked every time.

### "Enter your password to reconnect. The saved credential is unavailable."

The profile uses SQL authentication, and SQL Studio could not read its saved password: **Remember password** was cleared, the credential store is locked, or the profile was created before saved passwords existed. Double-click the server, enter the password and connect once with **Remember password** checked.

### Why did my first query not run after connecting?

On a real server, the first tab opens with `SELECT @@SERVERNAME AS ServerName, DB_NAME() AS DatabaseName;` ready for review. SQL Studio never runs SQL on a server until you press **F5**, **Ctrl+Enter** or **Execute**. Only the SQLite sample runs its starter query on its own. At startup, SQL Studio reopens saved connections in the background but never replays scripts.

### USE fails on Azure SQL Database

Azure SQL Database [does not switch databases with USE](https://learn.microsoft.com/en-us/sql/t-sql/language-elements/use-transact-sql). Choose **Open another database…** at the end of the toolbar's database list, or open another connection with the target database.

### "Unlock the system credential store and try deleting again."

Deleting a connection also deletes its saved password. When the credential store is locked, SQL Studio keeps the profile rather than leaving an orphaned password behind. Unlock your keychain or keyring and delete again.

## Running queries

### Why did the Production guard ask me?

The connection is tagged **Production**, and SQL Studio could not prove that every statement of the script only reads. It asks for anything other than a `SELECT` without `INTO`, `DECLARE`, a variable assignment, `PRINT`, `SET STATISTICS`, `SET TRANSACTION ISOLATION LEVEL` and harmless ON/OFF options. A single `EXEC`, `IF`, `BEGIN TRANSACTION` or syntax error anywhere in the script is enough, even in a later batch.

Select only the statements you want and run the selection, or click **Run on Production** after checking the server and database. The tutorial [Work safely on Production](/tutorials/production) lists the rules with examples. The guard protects your own work; it is not a permission system.

### Why do I see only 1,000 rows?

The grid keeps at most 1,000 rows per result set, and the status bar shows **(limit)**. A standalone `SELECT * FROM schema.object` is also capped at 1,001 rows on the server while **Query → Limit simple SELECT \*** is on. Aggregate or page through the data in SQL to see more. See [Limits](/reference/limits).

### My query stopped after 60 seconds

On SQL Server, each batch has a 60-second command timeout. The SQLite sample has none. Split the work into smaller batches, add the right indexes, or run long maintenance with a dedicated tool.

### A query hangs. How do I stop it?

Press **Esc** (or the stop button) to request cancellation. If the server does not respond, press **Esc** again while **Cancelling…** is shown: SQL Studio closes the session, and the server rolls back any open transaction. Reconnect to continue. Cancelling never undoes work that was already committed.

### SQLCMD commands such as :r or :setvar do not work

They are commands of the `sqlcmd` tool, not T-SQL, so SQL Server rejects them. SQL Studio supports `GO` and `GO n` as batch separators.

### Can I connect to PostgreSQL, MySQL or my own SQLite file?

No. SQL Studio connects to Microsoft SQL Server and Azure SQL Database. The only SQLite database is the built-in, in-memory sample.

## Execution plans

### Why is there no plan on the SQLite sample?

Execution plans come from SQL Server's `SHOWPLAN_XML` and `STATISTICS XML`. SQLite has neither, so the **Plan** tab of a sample tab says: **Execution plans need SQL Server. The SQLite sample has no SHOWPLAN or STATISTICS XML, so SQL Studio cannot show its plans.** Use a SQL Server connection, for example [LocalDB](/tutorials/localdb).

### "Estimated plan refused"

Your script changes an option that controls plan mode, such as `SET SHOWPLAN_XML OFF` or `SET NOEXEC ON`. Such a statement could turn plan mode off and let later batches run, so SQL Studio refuses the whole script before sending anything. Remove the statement: SQL Studio turns `SHOWPLAN_XML` on and off itself.

### The estimated plan of a script that creates a table fails

Under plan mode, nothing runs, so a table created earlier in the script does not exist yet when a later statement is compiled. Create the table first, then ask for the plan of the statements that use it.

## AI assistant

### The panel keeps asking me to sign in to ChatGPT or Claude

SQL Studio checks the official client's session before each send. The panel tells you what it found:

| Panel shows | What to do |
| --- | --- |
| **Official client required** | Install the [Codex CLI](https://developers.openai.com/codex/cli/) for ChatGPT or [Claude Code](https://code.claude.com/docs/en/setup) for Claude, then click **Refresh**. |
| **Use your subscription** | Click **Sign in with ChatGPT** or **Sign in with Claude Code** and finish in your browser. |
| **Finish in your browser** | Complete the sign-in in the browser and return. |
| **Check the official client** | Run the command shown, `codex login` or `claude auth login --claudeai`, in a terminal, then click **Refresh**. |

Your plan must include access to the client and the model you choose. SQL Studio never switches to an API key on its own.

### An API provider says to set a key

For **OpenAI · API** and **Claude · API**, enter a key in **Settings** or set `OPENAI_API_KEY` or `ANTHROPIC_API_KEY` before you start SQL Studio. Keys typed in **Settings** stay in memory until you quit. If requests fail with **Check the model, key and quota.**, check that the model supports Chat Completions (OpenAI) or the Messages API (Anthropic) and that your account has quota.

### Ollama does not answer

Ollama must listen on `127.0.0.1:11434` on this computer. Install a model, then choose **Ollama · local** and enter the model's exact name with **Custom model…** or pick a preset that you installed. On a computer you share, start Ollama under your own account first: SQL Studio cannot tell Ollama from another program listening on that port.

### Does the assistant see my data?

Not by default. The provider receives your question, the recent conversation, the SQL dialect and what you attach; database tasks also share schema names, generated SQL, validation codes and result column names. Result values stay local unless you choose to share a limited preview. See [Control access to your data](/ai/privacy) and [Run an Agent task](/tutorials/agent-task).

## Git

### SQL Studio asks "Trust this repository?"

The repository's own settings or hooks can make Git run programs on your computer, and you did not create it in SQL Studio. The dialog lists what it found, such as a hook or a `core.hookspath` setting. SQL Studio also asks about partial clones and about an `origin` that pushes to a folder on this computer. Choose **Trust** only for a source you know; **Cancel** leaves the repository untouched. The answer lasts until you quit. Repositories you clone or create in SQL Studio never ask. See [Version scripts with Git](/tutorials/git-scripts).

### Git says "Install Git and make it available on PATH."

SQL Studio runs the `git` program. Install Git, make sure `git --version` works in a terminal, and restart SQL Studio.

### Push fails without asking for my password

SQL Studio runs Git without a terminal, so Git cannot prompt there. Configure a credential helper and sign in once from a terminal. Use plain `https://` URLs without user names or tokens: SQL Studio refuses URLs with credentials.

## Settings and data

### How do I reset my settings?

Quit SQL Studio and delete `settings.json`. On Windows it is in `%APPDATA%\stescobedo92\SqlStudio\config`, on macOS in `~/Library/Application Support/com.stescobedo92.SqlStudio` and on Linux in `~/.config/sqlstudio`. The next launch uses English, the light theme, 100-row previews, **Limit simple SELECT \*** and **Save query history**.

To reset connections, histories or everything, follow [Files and storage](/reference/files#reset-everything).

### "Could not load saved connections. Check connections.json."

The file is not valid: a field is unknown or a value is not allowed. SQL Studio starts with an empty workspace and does not overwrite the file. Fix or remove `connections.json` while SQL Studio is closed. See [Files and storage](/reference/files#connections-json).

### The history panels say "Changes in memory only"

SQL Studio could not reach the credential store or write the encrypted archive. New entries are kept in memory until you quit. Unlock the credential store and reopen the history to retry before quitting.

### Can I use SQL Studio in Spanish?

Yes. Choose **View → Español**. The choice is remembered. SQL text, results and database object names never change with the language.
