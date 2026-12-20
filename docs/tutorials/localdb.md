---
title: Connect to LocalDB
description: A beginner tutorial. Install SQL Server Express LocalDB, connect to (localdb)\MSSQLLocalDB with Windows authentication, create a practice database with sample data and explore it in Object Explorer.
---

# Connect to LocalDB

<Badge type="tip" text="Beginner" /> · 25 minutes

SQL Server Express LocalDB is a free, lightweight SQL Server engine that runs on demand under your own Windows account. It is the easiest way to practice T-SQL features that the SQLite sample does not have: `GO` batches, transactions, execution plans and the Production guard.

| | |
| --- | --- |
| **You need** | Windows, SQL Studio and the [.NET 10 runtime](https://dotnet.microsoft.com/download/dotnet/10.0), which the Windows package requires. |
| **You will have** | A saved connection to `(localdb)\MSSQLLocalDB` and a `SqlStudioPractice` database with three related tables that later tutorials reuse. |
| **Engine** | SQL Server Express LocalDB. |

::: info Not on Windows?
LocalDB runs only on Windows. On macOS or Linux, use any **test** SQL Server you can reach, for example a SQL Server container. Choose the **SQL Server** sign-in method in step 3 instead of **Windows**, then continue from step 5.
:::

## Step 1: Install LocalDB

Follow Microsoft's [SQL Server Express LocalDB](https://learn.microsoft.com/sql/database-engine/configure-windows/sql-server-express-localdb) page. In short, you can install it:

- from the SQL Server Express installer, by selecting **LocalDB**, or
- from the Visual Studio Installer, as the **SQL Server Express LocalDB** individual component or as part of a data or web development workload.

Then check that the default instance exists. Open a terminal and run:

```powershell
SqlLocalDB info
SqlLocalDB info MSSQLLocalDB
```

**You should see** `MSSQLLocalDB` in the first list. The second command shows its version and whether it is **Running** or **Stopped**. A stopped instance is fine: it starts when a client connects.

::: tip If MSSQLLocalDB is missing
Create and start it with `SqlLocalDB create MSSQLLocalDB` and `SqlLocalDB start MSSQLLocalDB`. See Microsoft's [SqlLocalDB utility](https://learn.microsoft.com/sql/tools/sqllocaldb-utility) reference for every option.
:::

## Step 2: Open the connect dialog

In SQL Studio, click **Connect** in the toolbar, or choose **Connection → Connect to SQL Server…**. The dialog has four sign-in methods across the top: **Windows**, **SQL Server**, **Microsoft Entra ID** and **Azure SQL**.

## Step 3: Fill in the form

| Field | Value |
| --- | --- |
| Sign-in method | **Windows** |
| **Server** | `(localdb)\MSSQLLocalDB` |
| **Database** | Leave empty to use your login's default database, usually `master`. |
| **Trust server certificate** | Leave it cleared. |
| **Environment** | **None** or **Development**. |

![The Connect to SQL Server dialog with its four sign-in methods, the server fields, Trust server certificate and the Environment row](/screenshots/en/connect-sql.png)

The picture shows the **SQL Server** sign-in method, which adds **Username**, **Password** and **Remember password**. With **Windows**, the form has only **Server** and **Database**, and the hint under it reads **Uses your current Windows or Kerberos identity.** No user name or password is needed: LocalDB runs under your own Windows account.

Click **Connect**.

::: warning Trust server certificate
SQL Studio requests an encrypted connection and validates the server certificate by default. **Trust server certificate** skips that validation. Turn it on only if the connection fails with a certificate error, and only for a known local test instance such as LocalDB.
:::

## Step 4: Check the connection

**You should see**:

- a new server row, `(localdb)\MSSQLLocalDB`, with a green server icon in Object Explorer;
- the database selector in the toolbar showing the active database, usually `master`;
- a tab named **Query1.sql** that contains:

  ```sql
  SELECT @@SERVERNAME AS ServerName,
         DB_NAME() AS DatabaseName;
  ```

This first query is ready for review and does not run on its own. Press **F5** to run it. **You should see** one row with your LocalDB instance name and the database name.

![Object Explorer with the LocalDB connection expanded next to the sample connection](/screenshots/en/explorer-connections.png)

SQL Studio saves the connection profile on this computer, so it is in the list the next time you start the app. See [Saved connections](/connect/saved-connections).

::: details What if it fails?
Open **Details** in the dialog to read the driver message. Common causes:

| Message contains | What to do |
| --- | --- |
| `network-related or instance-specific error` | The instance name is wrong, or LocalDB is not installed. Run `SqlLocalDB info` again and copy the name exactly, including `(localdb)\`. |
| `certificate` | Check **Trust server certificate** for this local instance and connect again. |
| `Could not start .NET 10 or later` | Install the .NET 10 runtime and keep the `driver` folder beside `sql-studio.exe`. |

**Copy error** copies the full message. Remove identifying information before you share it.
:::

## Step 5: Create a practice database

Later tutorials use a database named `SqlStudioPractice`. Create it in one of two ways.

**With the explorer**

1. Right-click the server row or **Databases** and choose **New Database**.
2. The dialog shows the server it will use. Type `SqlStudioPractice` in **Database name** and click **Create**.

SQL Studio opens a new tab, runs `CREATE DATABASE` and reports **Database created · SqlStudioPractice** in **Messages**. The database list refreshes on its own.

**With SQL**

```sql
CREATE DATABASE SqlStudioPractice;
```

Run it in any tab of the LocalDB connection, then choose **Connection → Refresh catalog**.

::: tip Prefer temporary tables?
If you only want to experiment for a few minutes, skip this step and use `#temp` tables, as shown in [step 9](#step-9-or-use-temporary-tables). They disappear when the session closes, but Object Explorer and autocompletion do not list them.
:::

## Step 6: Create the tables and sample data

Open a new tab on the LocalDB connection (**Ctrl+N**), paste this script and press **F5**. It switches the session to the practice database, then creates three tables that mirror the SQLite sample: 10 customers, 5 products and 60 orders.

```sql
USE SqlStudioPractice;
GO

CREATE TABLE dbo.Customers (
    CustomerId int           NOT NULL CONSTRAINT PK_Customers PRIMARY KEY,
    Name       nvarchar(100) NOT NULL,
    City       nvarchar(60)  NOT NULL
);

CREATE TABLE dbo.Products (
    ProductId int           NOT NULL CONSTRAINT PK_Products PRIMARY KEY,
    Name      nvarchar(100) NOT NULL,
    Price     decimal(10,2) NOT NULL
);

CREATE TABLE dbo.Orders (
    OrderId    int          NOT NULL CONSTRAINT PK_Orders PRIMARY KEY,
    CustomerId int          NOT NULL CONSTRAINT FK_Orders_Customers REFERENCES dbo.Customers (CustomerId),
    ProductId  int          NOT NULL CONSTRAINT FK_Orders_Products REFERENCES dbo.Products (ProductId),
    Quantity   int          NOT NULL,
    OrderDate  date         NOT NULL,
    Status     nvarchar(20) NOT NULL
);
GO

INSERT INTO dbo.Customers (CustomerId, Name, City) VALUES
    (1, N'Ana Torres', N'Monterrey'),
    (2, N'Luis Herrera', N'Guadalajara'),
    (3, N'Sofía Vargas', N'Puebla'),
    (4, N'Diego Castro', N'Querétaro'),
    (5, N'Valeria Mendoza', N'Mexico City'),
    (6, N'Emilio Ramos', N'Mérida'),
    (7, N'Mariana Silva', N'Toluca'),
    (8, N'Daniel Cruz', N'León'),
    (9, N'Andrea Luna', N'Chihuahua'),
    (10, N'Raúl Flores', N'Tijuana');

INSERT INTO dbo.Products (ProductId, Name, Price) VALUES
    (1, N'Keyboard', 1350.00),
    (2, N'Monitor', 6899.00),
    (3, N'Headphones', 1299.50),
    (4, N'Camera', 2799.00),
    (5, N'Mouse', 549.90);

INSERT INTO dbo.Orders (OrderId, CustomerId, ProductId, Quantity, OrderDate, Status)
SELECT 1084 - n,
       n % 10 + 1,
       (n * 7) % 5 + 1,
       1 + n % 3,
       DATEADD(day, -n, CAST('20261218' AS date)),
       CASE n % 4 WHEN 0 THEN N'Shipped' WHEN 2 THEN N'Pending' ELSE N'Delivered' END
FROM (SELECT TOP (60) ROW_NUMBER() OVER (ORDER BY (SELECT NULL)) - 1 AS n
      FROM sys.all_objects) AS numbers;
```

**You should see** **Query completed · 75 rows affected** in the status bar (10 customers, 5 products and 60 orders), and the database selector now shows `SqlStudioPractice`. Because `USE` changed the session's database, SQL Studio reloaded the object list.

::: info One session per connection
Each connection has one session. `USE` changes the database for every tab of that connection, and so does choosing a database in the toolbar selector. To work in two databases side by side, open a second connection. See [Execute scripts](/run/).
:::

::: warning Common mistake: running the script twice
A second run fails with `There is already an object named 'Customers' in the database.` Nothing is duplicated. To start over, run the reset script at the end of this page.
:::

## Step 7: Explore the database in Object Explorer

1. Expand **Databases**, then `SqlStudioPractice`. Expand **Tables**: it shows **Tables (3)**.
2. Click the arrow beside `dbo.Orders`. The tree lists its columns with their types, marks the primary key and lists its indexes and constraints, including `FK_Orders_Customers` and `FK_Orders_Products`.
3. Right-click `dbo.Orders` to see what you can do with an object.

![The object context menu with Preview data, Script Table as and Properties](/screenshots/en/object-menu.png)

| Menu item | What it does |
| --- | --- |
| **Preview data** | Opens a preview tab and runs `SELECT TOP (100) * FROM [dbo].[Orders];`. |
| **Script Table as** | Generates `SELECT TOP (1000)`, `CREATE`, `ALTER`, `DROP`, `DROP AND CREATE`, `INSERT`, `UPDATE` or `DELETE` into a new tab, the clipboard or a file. Nothing runs. |
| **Properties** | Opens a read-only metadata query on columns, indexes and constraints. |

::: tip After a schema change
Object Explorer reads the catalog when you connect and when the database changes. After `CREATE TABLE` or `DROP TABLE` in the same database, choose **Connection → Refresh catalog**, or right-click the server and choose **Refresh**.
:::

## Step 8: Preview rows

Click the name `dbo.Customers` in the tree. A tab named **Customers.sql** opens with this generated query and runs it:

```sql
SELECT TOP (100) *
FROM [dbo].[Customers];
```

**You should see** the 10 customers. Click `dbo.Orders` next: with the default preview size of 100 rows, the preview shows all 60 orders. Without `ORDER BY`, SQL Server does not guarantee their order.

Then try a query of your own in a new tab:

```sql
SELECT c.City,
       COUNT(*)                  AS Orders,
       SUM(o.Quantity * p.Price) AS Revenue
FROM dbo.Orders AS o
JOIN dbo.Customers AS c ON c.CustomerId = o.CustomerId
JOIN dbo.Products  AS p ON p.ProductId  = o.ProductId
WHERE o.Status = N'Delivered'
GROUP BY c.City
ORDER BY Revenue DESC, c.City;
```

**You should see** five cities, with Querétaro first at `82788.00` and León last at `6598.80`: the same figures as in [Build a report on the sample](/tutorials/sample-report), now with SQL Server's `decimal` type.

## Step 9: Or use temporary tables

Temporary tables live in `tempdb` and belong to the session. Every tab of the connection can see them, and they disappear when you disconnect. Use them for quick experiments that should leave nothing behind.

```sql
CREATE TABLE #Scratch (
    Id    int IDENTITY(1,1) PRIMARY KEY,
    Label nvarchar(40) NOT NULL
);

INSERT INTO #Scratch (Label) VALUES (N'first'), (N'second'), (N'third');

SELECT Id, Label FROM #Scratch;
```

Open a second tab on the same connection and run `SELECT COUNT(*) FROM #Scratch;`. **You should see** `3`, because both tabs share the session.

## Reset the practice database

To start the later tutorials from scratch, drop the three tables:

```sql
USE SqlStudioPractice;
GO
DROP TABLE IF EXISTS dbo.Orders;
DROP TABLE IF EXISTS dbo.Products;
DROP TABLE IF EXISTS dbo.Customers;
```

`Orders` goes first because its foreign keys reference the other two tables. To remove the whole database, run `USE master;` followed by `DROP DATABASE SqlStudioPractice;` on the LocalDB connection. If a second connection is still using the database, disconnect it first.

## Common mistakes

| Symptom | Cause and fix |
| --- | --- |
| The new tables are not in Object Explorer | The catalog was read before they existed. Choose **Connection → Refresh catalog**. |
| `Invalid object name 'dbo.Customers'` | The session is on another database. Check the database selector, or start the script with `USE SqlStudioPractice;`. |
| The first query did not run after connecting | By design. On a real server, SQL Studio never runs SQL until you press **F5**, **Ctrl+Enter** or **Execute**. |
| `Invalid GO on line` | A `GO` line has extra text. Use `GO` alone, or `GO` followed by a positive number. |
| A preview shows fewer rows than expected | Previews use **Query → Preview 20 / 100 / 1,000 rows**. Write your own `SELECT` for more. |

## Next steps

- [Write joins with autocompletion](/tutorials/joins-autocomplete) uses these three tables.
- [Batches and transactions](/tutorials/batches-transactions) explains `GO`, temporary tables and the **Open transaction** badge.
- [Connect to a server](/connect/) covers every sign-in method, including SQL logins and Microsoft Entra ID.
