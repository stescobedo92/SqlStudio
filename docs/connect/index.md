---
title: Connect to SQL Server
description: Connect SQL Studio to SQL Server with Windows or SQL authentication, understand encryption and Trust server certificate, and fix common connection errors.
---

# Connect to SQL Server

SQL Studio connects to SQL Server with four sign-in methods. This page covers the two that use a server login, **Windows** and **SQL Server**, and the encryption settings that apply to all of them. For Microsoft Entra ID and Azure SQL Database, see [Azure SQL and Entra ID](/connect/azure).

**Prerequisites**

- A SQL Server instance that your computer can reach over the network, or a local instance such as LocalDB.
- A login with access to the database you want to use.

## Open the connection form

Use any of these:

- **Connect** in the toolbar.
- **Connection → Connect to SQL Server…**.
- **Connect** at the top of Object Explorer.

The form opens with four tabs, one per sign-in method:

| Sign-in method | Fields | Notes |
| --- | --- | --- |
| **Windows** | **Server**, **Database** | Uses your current Windows identity. On Linux and macOS it needs Kerberos. |
| **SQL Server** | **Server**, **Database**, **Username**, **Password** | The instance must allow SQL Server authentication. |
| **Microsoft Entra ID** | **Server**, **Database**, **Account (optional)** | See [Azure SQL and Entra ID](/connect/azure). |
| **Azure SQL** | **Server**, **Database**, **Account (optional)** | See [Azure SQL and Entra ID](/connect/azure). |

![The Connect to SQL Server form with the SQL Server tab selected, its server, database, username and password fields, the Trust server certificate and Remember password options, and Development chosen in the Environment row](/screenshots/en/connect-sql.png)

## The server name

Type the server the same way you would for any SQL Server client:

| You want | Type in **Server** |
| --- | --- |
| The default instance on a host | `sqlhost` or `sqlhost.example.com` |
| A named instance | `sqlhost\SQLEXPRESS` |
| A specific TCP port | `sqlhost,1433` |
| LocalDB on this computer | `(localdb)\MSSQLLocalDB` |

Leave **Database** empty to use the login's default database. You can switch databases later.

## Connect with Windows authentication

1. Open the connection form and select the **Windows** tab.
2. Type the server, for example `sqlhost\SQLEXPRESS`.
3. Optionally type a database, for example `Sales`.
4. Optionally choose an **Environment** tag. See [Environments](/connect/environments).
5. Choose **Connect**.

The form shows **Uses your current Windows or Kerberos identity.** Windows authentication uses the account you signed in to your computer with. On Linux and macOS it requires [Kerberos configuration](https://learn.microsoft.com/en-us/sql/connect/ado-net/sql/authentication-sql-server) and a valid ticket, for example one obtained with `kinit`.

## Connect with SQL authentication

1. Select the **SQL Server** tab.
2. Type the server and, optionally, the database.
3. Type the SQL login in **Username** and its password in **Password**.
4. Leave **Remember password** checked to save the password in your operating system's credential store, or clear it to type it each time. See [Saved connections](/connect/saved-connections).
5. Choose **Connect**.

SQL Studio passes the password to the driver through a private pipe and clears the field when you submit the form. The password is never written to the saved profile.

::: tip Keyboard
**Tab** and **Shift+Tab** move between fields, and **Enter** connects.
:::

## Encryption and Trust server certificate

SQL Studio always asks for an encrypted connection and, by default, validates the server's certificate. Validation proves that you reached the server you named and not an impostor.

Some test servers use a self-signed certificate that your computer doesn't trust. For a known test instance only, check **Trust server certificate**. SQL Studio still encrypts the connection but skips the certificate validation.

| Setting | Encryption | Certificate validation |
| --- | --- | --- |
| Default | Required | Yes |
| **Trust server certificate** checked | Required | No |
| Microsoft Entra ID or Azure SQL | Required | Always. The option is not offered. |

::: warning
Leave **Trust server certificate** cleared for production servers and for any server you reach over an untrusted network. Without validation, a machine in the middle could impersonate the server and read what you send, including SQL passwords.
:::

The **Trust server certificate** choice is part of the saved profile. A password remembered for a profile is tied to its server, database, login and this choice, so changing any of them asks for the password again.

## After you connect

The server appears in Object Explorer with its databases and objects. A new tab, `Query1.sql`, holds this query:

```sql
SELECT @@SERVERNAME AS ServerName,
       DB_NAME() AS DatabaseName;
```

It waits for you: nothing runs until you press **F5**. Run it to confirm the server and database before you run anything else.

The toolbar's database selector shows the active database. To change it:

- Open the database selector and choose another database. It is marked **Active** once the switch succeeds.
- Right-click a database in Object Explorer and choose **New Query**. SQL Studio switches the session to that database before opening the tab.
- Run `USE` in a script:

  ```sql
  USE Sales;
  SELECT DB_NAME() AS DatabaseName;
  ```

All tabs of a connection share one session, so a database switch applies to every tab of that connection. To work in two databases side by side, connect to the server a second time with a different **Database**.

## Example: LocalDB

LocalDB is a lightweight SQL Server that runs on demand on Windows. It suits learning and local development.

1. Open the connection form and select **Windows**.
2. In **Server**, type `(localdb)\MSSQLLocalDB`.
3. Check **Trust server certificate**. LocalDB presents a self-signed certificate, and SQL Studio's own LocalDB tests enable this option.
4. Choose **Connect**, then press **F5** on the `Query1.sql` tab.

Create a database and a table to experiment with:

```sql
CREATE DATABASE StudioDemo;
GO
USE StudioDemo;
GO
CREATE TABLE dbo.Notes
(
    Id      int IDENTITY(1, 1) PRIMARY KEY,
    Body    nvarchar(200) NOT NULL,
    Created datetime2 NOT NULL DEFAULT SYSDATETIME()
);
INSERT INTO dbo.Notes (Body) VALUES (N'First note'), (N'Second note');
SELECT Id, Body, Created FROM dbo.Notes;
```

After a schema change, choose **Connection → Refresh catalog** so that Object Explorer and autocompletion see the new table. The [LocalDB tutorial](/tutorials/localdb) continues from here.

## Connection timeouts

| Sign-in method | Time allowed to connect |
| --- | --- |
| Windows, SQL Server | 15 seconds |
| Microsoft Entra ID, Azure SQL | 120 seconds, to leave time for sign-in and MFA |

## When a connection fails

The form stays open and shows the first line of the error in red. Choose **Details** to read the full driver message in the **Connection error** view. **Copy error** copies it, and **Back** returns to the form.

::: tip Sharing an error
Remove server names, logins and other identifying details before you share a copied error.
:::

If you connect with the same server, database, login and sign-in method as a connection that is already open, SQL Studio selects the existing connection instead of opening a second one.

## Troubleshooting

| Symptom | Likely cause | What to try |
| --- | --- | --- |
| **Enter the server name.** | **Server** is empty. | Type a host, `host\instance` or `host,port`. |
| **Enter your SQL Server username.** | **Username** is empty on the **SQL Server** tab. | Type the SQL login. |
| An error about the certificate chain or a certificate that is not trusted | The server's certificate is self-signed or issued by an authority your computer doesn't trust. | Install the issuing certificate on your computer. For a known test instance, check **Trust server certificate**. |
| Login failed for a user | Wrong login or password, a disabled login, or no access to the database you typed. | Check the credentials. Leave **Database** empty to test the login's default database. |
| The server was not found or was not accessible | Wrong name, the instance is stopped, TCP is disabled, a firewall blocks the port, or the SQL Server Browser service is off for a named instance. | Check the name, start the instance, try `host,port`, open the port. |
| Login failed on the **SQL Server** tab although the password is right | The instance accepts Windows authentication only. | Ask the administrator to enable SQL Server and Windows authentication mode, or use **Windows**. |
| Windows authentication fails on Linux or macOS | No Kerberos ticket. | Configure Kerberos and get a ticket, for example with `kinit`. |
| The connection times out | The server is slow to answer or unreachable within 15 seconds. | Check the network path and the server's load. |

## Next steps

- [Azure SQL and Entra ID](/connect/azure)
- [Saved connections](/connect/saved-connections)
- [Environments](/connect/environments)
- [Run queries](/run/)
