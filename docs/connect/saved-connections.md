---
title: Saved connections
description: How SQL Studio saves connection profiles, reconnects at startup, remembers SQL passwords in the OS credential store, and the difference between Disconnect and Delete.
---

# Saved connections

SQL Studio remembers each successful connection on this computer as a profile. At the next start it lists them in Object Explorer and opens fresh sessions in the background, so you can pick up where you left off without retyping anything.

**What you'll learn**

- What a profile contains and where it is stored.
- How reconnecting works at startup and on demand.
- How **Remember password** uses your operating system's credential store.
- When to use **Disconnect** and when to use **Delete connection…**.

![Object Explorer with two saved connections: the local sample and a LocalDB server connected to master](/screenshots/en/explorer-connections.png)

## What SQL Studio saves

A profile is created when a connection succeeds. It holds:

| Saved in the profile | Never saved in the profile |
| --- | --- |
| Server, database and account or SQL login | SQL passwords |
| Sign-in method | Microsoft Entra tokens |
| **Trust server certificate** and **Remember password** choices | Scripts or results from the previous session |
| [Environment tag](/connect/environments) | |

Profiles live in `connections.json`:

| System | Folder |
| --- | --- |
| Windows | `%LOCALAPPDATA%\stescobedo92\SqlStudio\config` |
| macOS | `~/Library/Application Support/com.stescobedo92.SqlStudio` |
| Linux | `~/.config/sqlstudio` |

Files written by earlier versions load unchanged. A profile created before saved connections existed must be connected once to be saved.

::: warning Editing connections.json by hand
If the file can't be read, SQL Studio shows **Could not load saved connections. Check connections.json.** and refuses to overwrite it, so you can repair it. Each profile must have a server, and the same server, database, login and sign-in method may appear only once.
:::

## Reconnect at startup

When SQL Studio starts, it restores the list and opens a fresh session for each profile in the background:

- It opens at most three connections at a time and shows only one Microsoft sign-in at a time.
- It never replays scripts from a previous session. Your new tabs start with `SELECT @@SERVERNAME AS ServerName, DB_NAME() AS DatabaseName;`, which waits for **F5**.
- Windows authentication uses your current identity. Entra ID and Azure SQL may ask you to sign in or complete MFA again.
- A SQL authentication profile without a remembered password stays disconnected until you open it.
- The local sample runs its sales query as soon as it connects, as long as you haven't changed it.

A connection that fails at startup shows its error in **Messages** for that connection. The other connections continue.

## Reconnect on demand

| To | Do this |
| --- | --- |
| Reconnect a server | Double-click it in Object Explorer. |
| Reconnect the selected connection | **Connection → Reconnect**. |
| Reconnect from the context menu | Right-click the server and choose **Connect**. |

A single click selects a profile or expands its databases. Only a double-click reconnects.

If a SQL authentication profile has no remembered password, or the saved password is unavailable, the connection form opens with the profile filled in and the cursor in **Password**.

## Remember password

**Remember password** appears on the **SQL Server** tab and is checked by default. When it is checked, SQL Studio stores the password in your operating system's credential store after a successful connection:

| System | Credential store |
| --- | --- |
| Windows | Windows Credential Manager |
| macOS | Keychain |
| Linux | A Secret Service provider, such as GNOME Keyring |

Good to know:

- The saved password is tied to the profile's server, database, login and **Trust server certificate** choice. If you change any of them, SQL Studio asks for the password again and never sends the old one to a different destination.
- macOS and some Linux keyrings can ask for permission. SQL Studio shows **Updating secure storage…** while it waits.
- If the store is locked or unavailable, the connection still opens and SQL Studio says **Connected, but the password could not be saved. Enter it next time.**
- To stop remembering a password, disconnect the server, open the connection form with the same server, database and login, clear **Remember password** and connect. SQL Studio removes the stored password.
- Windows authentication, Entra ID and Azure SQL never store a password.

## Disconnect or Delete

| | **Disconnect** | **Delete connection…** |
| --- | --- | --- |
| Ends the session | Yes | Yes |
| Keeps the profile in Object Explorer | Yes | No |
| Keeps the tabs and their text | Yes | No, tabs and unsaved edits are removed |
| Removes the saved SQL password | No | Yes |
| Touches the remote server or its databases | No | No |
| Confirmation | **Disconnect server** · **Close the session and keep your tabs open?** | **Delete connection?** · **Saved login, tabs and unsaved edits will be removed.** |

You can disconnect from **Connection → Disconnect**, from the disconnect button at the top of Object Explorer or by right-clicking the server. **Delete connection…** is in the **Connection** menu and in the server's context menu.

::: danger
**Delete connection…** removes the tabs of that connection, including unsaved scripts. Save any script you want to keep with **Ctrl+S** first.
:::

If a transaction is open on the session, both actions first ask whether to commit or roll it back. See [Transactions](/run/transactions).

If SQL Studio can't remove the saved password because the credential store is locked, it shows **Unlock the system credential store and try deleting again.** and keeps the profile.

## The local sample

**Local sample (SQLite)** is a profile too. It runs an in-memory database that is rebuilt every time its session opens, and closing the session discards your changes.

- To bring it back after deleting it, choose **Connection → Open local sample**.
- The sample can't be tagged with an environment and never asks for confirmation before a run.

## Next steps

- [Environments](/connect/environments)
- [Transactions](/run/transactions)
- [Files and storage](/reference/files)
