---
title: Azure SQL and Entra ID
description: Sign in to SQL Server and Azure SQL Database with Microsoft Entra ID and MFA, work with one database per connection and create Azure databases.
---

# Azure SQL and Entra ID

SQL Studio signs in with Microsoft Entra ID interactively: Microsoft handles the password, MFA and any other challenge, and SQL Studio never sees your Microsoft password. Two tabs of the connection form use it.

| Tab | Use it for | What SQL Studio does |
| --- | --- | --- |
| **Microsoft Entra ID** | A server configured for Entra authentication | Connects to the server you type with Entra interactive sign-in. |
| **Azure SQL** | An Azure SQL Database logical server | Builds the full endpoint from the server name, uses encrypted TCP and requires a target database. |

**Prerequisites**

- Your computer can reach the server's SQL endpoint. For Azure SQL Database, a server firewall rule or a private endpoint usually has to allow your network.
- Your Microsoft Entra identity has access to the database you want to open.

## Connect to Azure SQL Database

1. Open the connection form with **Connect** and select the **Azure SQL** tab. The form title becomes **Azure SQL with Microsoft Entra ID**.
2. In **Server**, type the logical server name, such as `example`, or its full name, `example.database.windows.net`.
3. In **Database**, type the database you want to open, or `master`. This field is required.
4. Optionally type your account in **Account (optional)**, for example `user@example.com`. It is a sign-in hint that preselects the account.
5. Optionally choose an **Environment** tag. See [Environments](/connect/environments).
6. Choose **Connect** and complete Microsoft sign-in.

![The connection form on the Azure SQL tab, titled Azure SQL with Microsoft Entra ID, with server, database and optional account fields, and Production chosen in the Environment row](/screenshots/en/connect-entra.png)

### How SQL Studio reads the server name

| You type | SQL Studio connects to |
| --- | --- |
| `example` | `tcp:example.database.windows.net,1433` |
| `example.database.windows.net` | `tcp:example.database.windows.net,1433` |
| `example.database.windows.net,1444` | `tcp:example.database.windows.net,1444` |

A name without a dot gets the `.database.windows.net` suffix. Full names in the `database.usgovcloudapi.net`, `database.chinacloudapi.cn` and `database.cloudapi.de` domains also work. Anything else shows **Use an Azure SQL server name or its full DNS name.**

::: tip
If you type an Azure SQL host on the **Microsoft Entra ID** tab, SQL Studio switches the profile to **Azure SQL** for you.
:::

## Connect with Microsoft Entra ID

Use the **Microsoft Entra ID** tab for SQL Server instances and other servers that accept Entra authentication.

1. Select **Microsoft Entra ID**.
2. Type the **Server** and, optionally, the **Database**.
3. Optionally type your account as a sign-in hint.
4. Choose **Connect** and complete the sign-in.

## Sign-in and MFA

| System | What happens |
| --- | --- |
| Windows | The Windows account dialog opens with the SQL Studio window as its parent. The form says **Sign in with Microsoft in the Windows account dialog.** |
| macOS, Linux | Your browser opens Microsoft's sign-in page. The form says **Sign in to Microsoft in your browser.** |

Complete the password step, MFA and any other challenge that your organization requires. SQL Studio allows up to 120 seconds for an Entra connection. Microsoft's sign-in services may keep their own session, so a later connection can finish without a prompt.

Entra connections always encrypt and always validate the server certificate. **Trust server certificate** is not offered on these tabs, and **Remember password** doesn't apply, because SQL Studio never handles your Microsoft password.

At startup, SQL Studio reconnects saved Entra profiles one at a time, so you never get two Microsoft prompts at once. Each can ask you to sign in or complete MFA again.

## One database per connection

Azure SQL Database [does not switch databases with `USE`](https://learn.microsoft.com/en-us/sql/t-sql/language-elements/use-transact-sql). SQL Studio follows that model:

- The connection opens the database you typed in **Database**.
- The database selector in the toolbar lists only that database, plus **Open another database…**.
- **Open another database…** opens the connection form with the same server and account and an empty **Database** field. Connecting creates a second connection for the other database.

```sql
-- On Azure SQL Database, this fails instead of switching:
USE OtherDatabase;
```

Run the next query on each connection to see where you are:

```sql
SELECT @@SERVERNAME AS ServerName,
       DB_NAME() AS DatabaseName,
       SUSER_SNAME() AS SignedInAs;
```

SQL Studio recognizes Azure SQL Database by the engine edition the server reports, not only by the name you typed.

## Create an Azure database

1. Connect to the logical server. Any database works, `master` included.
2. Right-click the server or **Databases** in Object Explorer and choose **New Database Azure**.
3. Check the server named in the dialog. The dialog says **Uses master and Azure defaults. Charges may apply.**
4. Type a **Database name** and choose **Create**.

SQL Studio runs `CREATE DATABASE` through a separate connection to `master`. The new database gets Azure's default service level, which can incur charges. Your identity needs permission to create databases. Creation may take a while, and SQL Studio allows 180 seconds for it.

To open the new database, choose **Open another database…** in the database selector and type its name.

::: warning Costs
A new Azure SQL database is billed at Azure's default service level until you change or delete it. Check your subscription's pricing before you create one.
:::

For SQL Server instances, the same menu shows **New Database**. See [Databases](/explore/databases).

## Troubleshooting

| Symptom | What to try |
| --- | --- |
| **Enter the target database or master.** | Type a database in **Database**. The **Azure SQL** tab requires one. |
| **Use an Azure SQL server name or its full DNS name.** | Type `name` or `name.database.windows.net`, with an optional `,port`. |
| The connection times out or the server can't be reached | Add a firewall rule for your client's address, or connect through the private network that the server allows. |
| Sign-in succeeds but the login is refused | Your Entra identity has no user in that database. Ask an administrator to create one, or connect to a database where you have access. |
| The sign-in prompt never appears on Windows | Bring the SQL Studio window to the front and try again. If the message **No SQL Studio window is available for Microsoft sign-in. Try again from the app.** appears, reconnect from SQL Studio. |
| Sign-in was cancelled or failed | Open **Details** in the form. Microsoft sign-in errors include their error code. |
| `USE` fails | Expected on Azure SQL Database. Use **Open another database…**. |

## Next steps

- [Saved connections](/connect/saved-connections)
- [Environments](/connect/environments)
- [Run queries](/run/)
