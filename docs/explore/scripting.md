---
title: Script Table and View as
description: Generate SELECT, CREATE, ALTER, DROP, INSERT, UPDATE and DELETE scripts for tables and views, send them to a new tab, the clipboard or a file, and review them before you run them.
---

# Script Table and View as

**Script Table as** and **Script View as** generate SQL for a table or view: a `SELECT` of its columns, its `CREATE` definition, or a template for a change. The script goes to a new editor tab, the clipboard or a file. SQL Studio never runs a generated script. You read it, edit it and run it yourself.

**Prerequisites**

- A connection with the table or view in its catalog. See [Object Explorer](/explore/).
- To script `CREATE`, `ALTER` (views) and `DROP AND CREATE` on SQL Server, your login needs to see the object's definition, for example with `VIEW DEFINITION`.

## Generate a script

1. In Object Explorer, right-click a table or view.
2. Choose **Script Table as** (or **Script View as** for a view).
3. Choose an action, such as **CREATE**.
4. Choose where the script goes:

| Destination | Result |
| --- | --- |
| **New Query Editor Window** | A new tab named `<object>-<action>.sql`, for example `Customers-create.sql`. |
| **Clipboard** | The script is copied. The status bar shows **Copied to clipboard**. |
| **File…** | A new tab with the script, followed by the save dialog so you can store it as a `.sql` file. |

![The Script Table as menu with its actions and destinations](/screenshots/en/script-as.png)

The connection is busy while SQL Studio reads the metadata, and the script is limited to 4 MiB.

## The actions

| Action | What you get | How it is built |
| --- | --- | --- |
| **SELECT TOP (1000)** | A `SELECT` that names every column. | Column list from the catalog. |
| **CREATE** | The object's definition. | SQL Server Management Objects (SMO). |
| **ALTER** | Tables: a template that adds a column. Views: the view's `ALTER VIEW` definition. | Template (tables), SMO (views). |
| **DROP** | `DROP TABLE` or `DROP VIEW`. | Fixed text. |
| **DROP AND CREATE** | `DROP`, a `GO` line, then the `CREATE` script. | Fixed text and SMO. |
| **INSERT** | An `INSERT` with placeholders for the writable columns. | Template. |
| **UPDATE** | An `UPDATE` that sets every writable column, guarded by `WHERE 1 = 0`. | Template. |
| **DELETE** | A `DELETE` guarded by `WHERE 1 = 0`. | Template. |

Every name is schema-qualified and bracketed, such as `[dbo].[Customers]`, so names with spaces or keywords stay valid.

### SELECT TOP (1000)

```sql
SELECT TOP (1000) [CustomerId],
       [Name],
       [City]
FROM [dbo].[Customers];
```

This is a good starting point for a query: delete the columns you do not need and add a `WHERE` or `ORDER BY`.

### CREATE, ALTER (views) and DROP AND CREATE

SQL Studio asks SQL Server Management Objects to script the object over your open session, so Microsoft Entra credentials never leave the session. The `CREATE` script includes:

- the schema-qualified definition,
- indexes,
- keys, constraints and defaults,
- triggers, and
- extended properties.

It does not add a `USE` line, so it runs in whatever database is active when you run it. Statements are separated by `GO`.

```sql
CREATE TABLE [dbo].[Customers](
    [CustomerId] [int] IDENTITY(1,1) NOT NULL,
    [Name] [nvarchar](100) NOT NULL,
    [City] [nvarchar](60) NOT NULL,
 CONSTRAINT [PK_Customers] PRIMARY KEY CLUSTERED ([CustomerId] ASC)
) ON [PRIMARY]
GO
```

The exact text comes from SMO and your server version, so it can differ from this example.

**ALTER** on a view returns its current definition as `ALTER VIEW`, ready for you to change. An encrypted view cannot be scripted. **DROP AND CREATE** puts `DROP TABLE` or `DROP VIEW` first, then `GO`, then the `CREATE` script.

::: danger DROP removes data
**DROP** and **DROP AND CREATE** delete the object, and for a table, all its rows. Check the server and database in the status bar before you run them, and keep a backup.
:::

### ALTER on a table

A table's **ALTER** is a template that adds one column:

```sql
ALTER TABLE [dbo].[Customers]
    ADD <column_name> <data_type> NULL;
```

Replace both placeholders before you run it:

```sql
ALTER TABLE [dbo].[Customers]
    ADD [Email] nvarchar(256) NULL;
```

### INSERT

The **INSERT** template lists the columns you can write and a numbered placeholder for each one. Identity, computed, `rowversion` and generated-always columns are left out, because SQL Server fills them. When a table has no writable column, the template is `INSERT INTO … DEFAULT VALUES;`.

```sql
INSERT INTO [dbo].[Customers]
    ([Name], [City])
VALUES
    (@value1, @value2);
```

`@value1` and `@value2` are variables, so declare them or replace them with literals:

```sql
DECLARE @value1 nvarchar(100) = N'Ana Torres',
        @value2 nvarchar(60) = N'Monterrey';

INSERT INTO [dbo].[Customers]
    ([Name], [City])
VALUES
    (@value1, @value2);
```

### UPDATE and DELETE: the WHERE 1 = 0 guard

The **UPDATE** and **DELETE** templates end with `WHERE 1 = 0`. That condition is never true, so the template, run as generated, changes nothing. You must replace it with the condition you mean.

```sql
UPDATE [dbo].[Customers]
SET [Name] = @value1,
    [City] = @value2
WHERE 1 = 0;
```

```sql
DELETE FROM [dbo].[Customers]
WHERE 1 = 0;
```

An **UPDATE** needs at least one writable column. For a table with none, SQL Studio reports that the action is not supported.

## Review before you run

A generated script is text in the editor. Read it from top to bottom, then run it on purpose. Work through these steps, from the simplest change to the safest way to apply it.

1. **Replace every placeholder.** `<column_name>`, `<data_type>` and `@value1` are not valid until you replace or declare them.
2. **Write the real condition.** Replace `WHERE 1 = 0` with a condition that selects only the rows you mean, and keep only the columns you want to change:

   ```sql
   UPDATE [dbo].[Customers]
   SET [City] = N'Puebla'
   WHERE [CustomerId] = 42;
   ```

3. **Count first.** Run the same condition as a `SELECT` to see how many rows it matches:

   ```sql
   SELECT COUNT_BIG(*) AS RowsToChange
   FROM [dbo].[Customers]
   WHERE [CustomerId] = 42;
   ```

4. **Run it inside a transaction** and check the result before you keep it:

   ```sql
   BEGIN TRANSACTION;

   UPDATE [dbo].[Customers]
   SET [City] = N'Puebla'
   WHERE [CustomerId] = 42;

   SELECT [CustomerId], [Name], [City]
   FROM [dbo].[Customers]
   WHERE [CustomerId] = 42;
   ```

   The status bar then shows **Open transaction**. Click it to **Commit** or **Roll back**. See [Transactions](/run/transactions).

5. **Check the target.** The status bar and the tab show the server, database and environment. On a connection tagged **Production**, a script that changes data asks **Run on Production?** before it runs. See [Production guard](/run/production).

::: warning A template is not a migration
The templates cover one object at a time. They do not know about foreign keys in other tables, application code or data that depends on the change. Treat them as a starting point.
:::

## The SQLite sample

The sample supports the same menu with a few differences:

| Action | On the sample |
| --- | --- |
| **SELECT LIMIT 1000** | Replaces **SELECT TOP (1000)** and ends with `LIMIT 1000`. |
| **CREATE** | The definition SQLite stored for the table or view. |
| **ALTER** | Available for tables (the same template). Not offered for views. |
| Names | Quoted with double quotes, such as `"main"."Orders"`. |

```sql
SELECT "Id",
       "CustomerId",
       "ProductId",
       "Quantity",
       "OrderDate",
       "Status"
FROM "main"."Orders"
LIMIT 1000;
```

Changes to the sample last only for the session. Closing it discards them.

## Troubleshooting

| Message or problem | What it means |
| --- | --- |
| **Object not found or metadata unavailable.** | The object was dropped or renamed, or you cannot see it. Refresh the catalog and try again. |
| **The view definition is encrypted.** | The view was created `WITH ENCRYPTION`. SMO cannot script its body. |
| **Unsupported script action.** | The action does not apply, for example **UPDATE** on a table without writable columns. |
| **Script exceeds 4 MiB.** | The definition is larger than the editor accepts. |
| Nothing happens | The connection is busy. Wait for the running query or press **Esc**. |
| `Must declare the scalar variable "@value1"` | Declare the placeholders or replace them with values. |

## Next steps

- Read the [Explorer reports](/explore/reports) to inspect keys, permissions and Query Store.
- Learn how [transactions](/run/transactions) and the [Production guard](/run/production) protect your changes.
- Save your scripts and commit them with [Git](/git).
