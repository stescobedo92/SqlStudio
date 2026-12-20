---
title: Files and storage
description: Where SQL Studio stores preferences, saved connections, the encrypted chat and query history archives and its credential store entries on Windows, macOS and Linux, what is encrypted, and how to reset each one.
---

# Files and storage

SQL Studio keeps a small amount of data on your computer: interface preferences, saved connection profiles, your snippets, two encrypted history archives, and a few entries in the operating system's credential store. It keeps nothing on a server of its own. This page lists every location and how to reset each item.

## Summary

| Data | File or entry | Encrypted | Reset |
| --- | --- | --- | --- |
| Preferences | `settings.json` | No: it holds no secrets | Delete the file |
| Saved connections | `connections.json` | No: it holds no passwords or tokens | **Delete connection…** in the app, or delete the file |
| Your snippets | `snippets.json` | No: keep secrets out of snippets | **Delete** in the snippet picker, or delete the file |
| Saved SQL passwords | Credential store, one entry per profile | By the operating system | **Delete connection…**, or remove the entry |
| AI chat history | `chat-history-v1.bin` | Yes, XChaCha20-Poly1305 | **×** on each conversation, or delete the file |
| Query history | `query-history-v1.bin` | Yes, XChaCha20-Poly1305 | **Query → History… → Clear all…**, or delete the file |
| History keys | Credential store, `chat-history-v1` and `query-history-v1` | By the operating system | Remove the entry, together with its archive |

## Folders per operating system

SQL Studio uses the standard per-user folders for the application identifier `com.stescobedo92.SqlStudio`. On Windows the settings live in the roaming profile, while connections and history stay on this computer.

| Data | Windows | macOS | Linux |
| --- | --- | --- | --- |
| `settings.json` | `%APPDATA%\stescobedo92\SqlStudio\config` | `~/Library/Application Support/com.stescobedo92.SqlStudio` | `~/.config/sqlstudio` |
| `connections.json`, `snippets.json` | `%LOCALAPPDATA%\stescobedo92\SqlStudio\config` | `~/Library/Application Support/com.stescobedo92.SqlStudio` | `~/.config/sqlstudio` |
| `chat-history-v1.bin`, `chat-history.lock` | `%LOCALAPPDATA%\stescobedo92\SqlStudio\data` | `~/Library/Application Support/com.stescobedo92.SqlStudio` | `~/.local/share/sqlstudio` |
| `query-history-v1.bin`, `query-history.lock` | `%LOCALAPPDATA%\stescobedo92\SqlStudio\data` | `~/Library/Application Support/com.stescobedo92.SqlStudio` | `~/.local/share/sqlstudio` |

On Linux, `$XDG_CONFIG_HOME/sqlstudio` replaces `~/.config/sqlstudio` and `$XDG_DATA_HOME/sqlstudio` replaces `~/.local/share/sqlstudio` when those variables are set. On macOS, all five files share one folder.

::: tip Open the folder quickly
On Windows, paste `%LOCALAPPDATA%\stescobedo92\SqlStudio` or `%APPDATA%\stescobedo92\SqlStudio` into the File Explorer address bar. On macOS, use **Go → Go to Folder…** in Finder with `~/Library/Application Support/com.stescobedo92.SqlStudio`.
:::

## settings.json

Your interface preferences, written as plain JSON whenever you change one of them:

```json
{
  "language": "en",
  "theme": "light",
  "preview_rows": 100,
  "limit_simple": true,
  "save_history": true
}
```

| Key | Menu | Default |
| --- | --- | --- |
| `language` | **View → English** / **Español** (`en` or `es`) | `en` |
| `theme` | **View → Light theme** / **Dark theme** (`light` or `dark`) | `light` |
| `preview_rows` | **Query → Preview 20 / 100 / 1,000 rows** | `100` |
| `limit_simple` | **Query → Limit simple SELECT \*** | `true` |
| `save_history` | **Query → Save query history** | `true` |

A missing key takes its default, and a file that cannot be read gives the defaults. **To reset your preferences**, quit SQL Studio and delete `settings.json`.

## connections.json

Every connection that opened successfully is saved here, so the list survives a restart. The file is a plain JSON array of profiles:

```json
[
  {
    "auth": "demo",
    "server": "SQLite",
    "database": "",
    "user": "",
    "trust": false,
    "remember_password": false
  },
  {
    "auth": "sql",
    "server": "db.example.com",
    "database": "Reports",
    "user": "report_reader",
    "trust": false,
    "remember_password": true,
    "environment": "production"
  }
]
```

| Field | Meaning |
| --- | --- |
| `auth` | `windows`, `sql`, `entra`, `azure`, or `demo` for the sample |
| `server`, `database`, `user` | As entered in the connect dialog. `user` is the SQL login or the optional Entra account. |
| `trust` | **Trust server certificate**. Never allowed for Entra or Azure SQL. |
| `remember_password` | **Remember password**, SQL authentication only |
| `environment` | `development`, `test` or `production`. Written only when a tag is set. |

The file never contains a password, an Entra token or a connection string. Files from earlier versions, without `environment`, load unchanged.

SQL Studio checks the file when it starts. An unknown field, an empty server, a duplicate login, `trust` on an Entra profile or an unknown environment makes it refuse the whole file, show **Could not load saved connections. Check connections.json.** and start with an empty workspace. It then refuses to overwrite the damaged file, so nothing is lost while you fix it.

| File state | What you see |
| --- | --- |
| Missing | Only **Local sample (SQLite)**. A first launch looks like this. |
| `[]` | No connections at all: you deleted the sample too. **Connection → Open local sample** brings it back. |
| Damaged | The error above and an empty workspace. |

**To reset your connections**, delete them in the app with **Delete connection…**, which also removes each saved password. Deleting `connections.json` while SQL Studio is closed resets the list to the sample, but leaves saved passwords in the credential store: remove them as described below.

## snippets.json

The snippets you save with **Edit → Save selection as snippet…**. See [Snippets](/editor/snippets). The built-in snippets are part of the app and are not in this file. The file is a plain JSON array:

```json
[
  {
    "title": "Mark orders as shipped",
    "prefix": "ship",
    "body": "UPDATE ${1:dbo.Orders}\nSET Status = 'Shipped'\nWHERE ${2:Id = 0};"
  }
]
```

| Field | Meaning |
| --- | --- |
| `title` | The title in the picker. One line of up to 80 characters. |
| `prefix` | What you type before **Ctrl+Space**: 1 to 32 letters, digits or underscores, unique without regard to case |
| `body` | The SQL, up to 64 KiB, with its placeholders |

- **Limits:** 200 snippets. Each snippet is checked like one you save in the app.
- **Not encrypted:** keep passwords and other secrets out of your snippets.
- **When it is read:** the first time you open the snippet picker (**Ctrl+J**), the command palette or the suggestion list.

SQL Studio refuses the whole file when it cannot read it, when it holds more than 200 snippets, an unknown field, an invalid snippet or two snippets with the same prefix. It then shows **Could not load snippets.json. Fix or delete it to keep your snippets.**, keeps only the built-in snippets and never overwrites the file.

**To delete one snippet**, click **Delete** on it in **Edit → Insert snippet…**. **To delete them all**, quit SQL Studio and delete `snippets.json`.

## Credential store entries

SQL Studio uses the operating system's credential store for secrets: **Windows Credential Manager**, the **macOS Keychain**, or a **Secret Service** provider on Linux, such as GNOME Keyring or KWallet. All entries use the service name `com.stescobedo92.sqlstudio`.

| Account | Content | Created when |
| --- | --- | --- |
| A 64-character hexadecimal name | The SQL password of one profile | You connect with SQL authentication and **Remember password** checked |
| `chat-history-v1` | The random 256-bit key of the chat history archive | The first conversation is saved |
| `query-history-v1` | The random 256-bit key of the query history archive | The first editor run is recorded |

The account name of a password is a SHA-256 hash of the profile's server, database, user and **Trust server certificate** setting. Editing `connections.json` to point a profile at another server therefore never hands the saved password to that server: the lookup finds nothing, and SQL Studio asks for the password. The environment tag is not part of the hash.

| System | Where to see the entries |
| --- | --- |
| Windows | **Control Panel → Credential Manager → Windows Credentials**. Each is a generic credential named `<account>.com.stescobedo92.sqlstudio`, for example `chat-history-v1.com.stescobedo92.sqlstudio`. |
| macOS | **Keychain Access**, login keychain: passwords whose name is `com.stescobedo92.sqlstudio`. |
| Linux | Your Secret Service manager, such as **Passwords and Keys** (Seahorse) for GNOME Keyring: items for the service `com.stescobedo92.sqlstudio`. |

If the store is locked or unavailable, SQL Studio keeps working: you type the SQL password when you reconnect, and the history panels warn that changes are in memory only.

## Chat history: chat-history-v1.bin

Completed AI questions and answers, saved per connection and database. See [Resume a conversation](/ai/) and [Control access to your data](/ai/privacy).

- **Content:** for each conversation, the opening question, the exchanges, the provider, the model, the mode and the time. Conversations are grouped by a hash of the sign-in method, server, user and database.
- **Excluded:** SQL, plan and error attachments, result grids, approvals, account credentials and API settings.
- **Limits:** 50 conversations and 8 MiB of text in total, 100 exchanges and 1 MiB per conversation. The oldest entries expire first.
- **Encryption:** XChaCha20-Poly1305 with a fresh random nonce on every write, using the `chat-history-v1` key. Writes go to a temporary file that replaces the archive at once. `chat-history.lock` serializes access between windows and processes.

**To delete one conversation**, open **AI Chat → History** and click **×** on its row. **To reset the whole chat history**, quit SQL Studio and delete `chat-history-v1.bin`. You may also remove the `chat-history-v1` credential entry, but never remove only the key: without it, the existing archive cannot be read, and SQL Studio never replaces an archive it cannot verify.

## Query history: query-history-v1.bin

The scripts you ran from the editor with **F5**, **Ctrl+Enter** or **Execute**. See [Query history](/run/history).

- **Content:** the SQL exactly as it ran, the local start time, the server and database names, the duration, the row counts and the first line of any error. Never a login, password, token or connection string, unless you typed one into the SQL itself.
- **Not recorded:** explorer previews, reports, metadata lookups, estimated plans and chat or agent queries.
- **Limits:** 500 entries and 4 MiB of text. A script over 256 KiB keeps its beginning and the marker `-- [SQL Studio history: script truncated]`, so it can be copied but not reopened.
- **Encryption:** the same scheme as the chat history, with its own key, `query-history-v1`, and its own lock file, `query-history.lock`.

**To stop recording**, clear **Query → Save query history**; saved entries stay until you delete them. **To delete one entry**, select it in **Query → History…** and click **Delete**. **To delete everything**, click **Clear all…** and confirm, or quit SQL Studio and delete `query-history-v1.bin`.

## Not stored on disk

| Data | Where it lives |
| --- | --- |
| API keys typed in **Settings** | Memory only, until you quit. Use `OPENAI_API_KEY` or `ANTHROPIC_API_KEY` to avoid typing them each time. |
| Custom model IDs typed in **Settings** | Memory only |
| ChatGPT and Claude subscription sign-ins | The official clients (Codex CLI and Claude Code) manage them. |
| Microsoft Entra sign-in | Handled by Microsoft's sign-in components, which may keep their own session state. SQL Studio does not save tokens. |
| Answers to **Trust this repository?** | Memory only, until you quit |
| Items you chose recently in the [command palette](/editor/palette) | Memory only, until you quit |
| Open tabs and their text | Memory only. Save scripts with **Ctrl+S**. SQL Studio restores saved connections at startup, never their tabs or scripts. |
| Results, plans and messages | Memory only, until the next run or until you close the tab |

## Files you choose

Scripts saved with **Save as…**, CSV exports, `.sqlplan` files and scripts generated with **Script Table as → File…** go wherever you save them. SQL Studio does not track them.

## Reset everything

1. In SQL Studio, delete your saved connections with **Delete connection…** to remove their saved passwords. Clear the query history and delete chat conversations if you want them gone right away.
2. Quit SQL Studio.
3. Delete the folders listed in [Folders per operating system](#folders-per-operating-system).
4. Remove any remaining credential entries for `com.stescobedo92.sqlstudio`.
5. On Linux, if you added SQL Studio to the application menu as the README describes, remove `com.stescobedo92.sqlstudio.desktop` from `~/.local/share/applications`, its icon from `~/.local/share/icons/hicolor/512x512/apps` and the `~/.local/bin/sql-studio` link.

The next launch starts like a first launch: English, light theme, and only the **Local sample (SQLite)** connection.
