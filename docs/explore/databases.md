---
title: Create databases
description: Create a database on SQL Server with New Database, or on Azure SQL Database with New Database Azure, and understand the master connection, the permissions it needs and the charges it can incur.
---

# Create databases

SQL Studio can create an empty database on the server you are connected to. On SQL Server the action is **New Database**. On an Azure SQL Database connection it is **New Database Azure**, which works through the server's `master` database and can incur charges.

**Prerequisites**

- An open connection to SQL Server or Azure SQL Database. The SQLite sample cannot create server databases.
- Permission to create databases (see [Permissions](#permissions)).
- An idle connection. The action waits while a query runs.

## Create a database on SQL Server

1. In Object Explorer, right-click the server, the **Databases** folder or a database. You can also use the database icon in the Object Explorer toolbar.
2. Choose **New Database**.
3. The dialog says **Create on the selected SQL Server instance.** and shows the server name below it in blue. Check that it is the server you mean.
4. Type a name in **Database name** and choose **Create**.

SQL Studio opens a new query tab and runs one statement on your session, with the name in brackets:

```sql
CREATE DATABASE [SalesLab];
```

When it succeeds, **Messages** shows **Database created · SalesLab**, and SQL Studio refreshes the catalog so the new database appears under **Databases**. Click it to make it the active database.

The database gets the server's defaults: SQL Server copies the `model` database and uses the instance's default file locations, collation and recovery model. To choose options yourself, write the statement in a query tab instead (see [Create with your own options](#create-with-your-own-options)).

The dialog is the confirmation for this action. Unlike a script you run with **F5**, **New Database** does not go through the [Production guard](/run/production) or the [query history](/run/history), so read the server name in the dialog before you choose **Create**.

::: tip Names with spaces or symbols
The name can have up to 128 characters, without control characters. SQL Studio brackets it and doubles any `]`, so `Sales Lab` or `Q1]Data` work as typed.
:::

## Create a database on Azure SQL Database

On a connection to Azure SQL Database, the menu item reads **New Database Azure**.

1. Right-click the server, **Databases** or the database and choose **New Database Azure**.
2. Read the dialog. It says **Uses master and Azure defaults. Charges may apply.** and shows the logical server name.
3. Type a name in **Database name** and choose **Create**.

Azure SQL Database creates databases only from the `master` database. SQL Studio therefore opens a second, temporary connection to `master` on the same server, with the same sign-in method and account, runs `CREATE DATABASE` there and closes that connection. Your session stays in its current database.

```sql
-- What SQL Studio runs on the temporary connection to master
CREATE DATABASE [SalesLab];
```

When it succeeds, **Messages** shows **Database created · SalesLab**. Azure SQL Database cannot switch databases on an open session, so to work in the new database:

1. Open the database selector in the toolbar.
2. Choose **Open another database…**.
3. Type the new name in **Database** and connect. SQL Studio opens it as a separate connection.

::: warning Charges
Without options, `CREATE DATABASE` on Azure SQL Database uses the default edition and service objective that Azure applies to new databases. That database is billed like any other in your subscription. Check the price before you create it, and delete databases you no longer need. To pick a specific tier, use [your own statement](#create-with-your-own-options).
:::

## Permissions

| Platform | What your login needs |
| --- | --- |
| SQL Server | Per Microsoft's documentation, `CREATE DATABASE`, `CREATE ANY DATABASE` or `ALTER ANY DATABASE` permission, for example through the `dbcreator` server role. |
| Azure SQL Database | Per Microsoft's documentation, the server admin login, the Microsoft Entra admin of the server, or a member of the `dbmanager` role in `master`. |

On Azure, the account must also be able to connect to `master`. A contained database user, which exists only inside one database, cannot.

## Create with your own options

**New Database** and **New Database Azure** always create a database with defaults. For anything else, write the statement in a query tab and run it yourself.

A database with explicit files on SQL Server (the folder must exist on the server):

```sql
CREATE DATABASE [SalesLab]
ON PRIMARY
    (NAME = N'SalesLab', FILENAME = N'D:\SQLData\SalesLab.mdf', SIZE = 64MB, FILEGROWTH = 64MB)
LOG ON
    (NAME = N'SalesLab_log', FILENAME = N'D:\SQLLogs\SalesLab_log.ldf', SIZE = 32MB, FILEGROWTH = 32MB);
```

A database with a chosen tier on Azure SQL Database. Connect with **Database** set to `master`, then run:

```sql
CREATE DATABASE [SalesLab]
( EDITION = 'GeneralPurpose', SERVICE_OBJECTIVE = 'GP_S_Gen5_1' );
```

To check the tier of a database on Azure, connect to it and run:

```sql
SELECT DB_NAME() AS database_name,
       DATABASEPROPERTYEX(DB_NAME(), 'Edition') AS edition,
       DATABASEPROPERTYEX(DB_NAME(), 'ServiceObjective') AS service_objective;
```

Statements you write yourself go through the usual checks: on a connection tagged **Production**, `CREATE DATABASE` asks **Run on Production?** first. See [Production guard](/run/production).

## From empty database to first table

A short path from a new database to working data on SQL Server:

1. Create the database with **New Database**, for example `SalesLab`.
2. Click `SalesLab` under **Databases** to make it active.
3. Open a query tab with **New query** (**Ctrl+N**) and run:

   ```sql
   CREATE TABLE dbo.Customers (
       CustomerId int IDENTITY(1, 1) PRIMARY KEY,
       Name nvarchar(100) NOT NULL,
       City nvarchar(60) NOT NULL
   );

   INSERT INTO dbo.Customers (Name, City)
   VALUES (N'Ana Torres', N'Monterrey'),
          (N'Luis Herrera', N'Guadalajara');
   ```

4. Choose **Connection → Refresh catalog**. `dbo.Customers` appears under **Tables**.
5. Click `dbo.Customers` to preview its rows.

## Delete a database you created

SQL Studio has no menu item to drop a database. If you created one by mistake, drop it from a query tab on another database, after checking the name twice:

```sql
DROP DATABASE [SalesLab];
```

On Azure SQL Database, run it while connected to `master`.

::: danger
`DROP DATABASE` deletes the database and all its data. There is no undo in SQL Studio.
:::

## Troubleshooting

| Message or problem | What to do |
| --- | --- |
| **Enter a value.** | Type a database name. |
| **Use up to 128 characters.** | Shorten the name and remove line breaks or other control characters. |
| `CREATE DATABASE permission denied in database 'master'` | Your login lacks the permission. See [Permissions](#permissions). |
| `Database 'SalesLab' already exists` | Choose another name. Refresh the catalog to see it. |
| The menu item is greyed out | The connection is busy or disconnected, or it is the SQLite sample. |
| The Azure database does not appear under **Databases** | Expected: Azure sessions show only their own database. Use **Open another database…**. |
| The statement times out | SQL Studio waits up to 180 seconds. Check whether the database exists before you try again. |

## Next steps

- Browse the new database in [Object Explorer](/explore/).
- Connect to a new Azure database with [Azure SQL and Entra ID](/connect/azure).
- Tag the connection with an [environment](/connect/environments).
