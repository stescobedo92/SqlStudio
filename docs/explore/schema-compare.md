---
title: Compare schemas
description: Compare two SQL Server databases or schemas, read the differences by object type with a diff of each script, and open a sync script that makes the target match the source, with destructive statements commented out until you ask for them.
---

# Compare schemas

**Connection → Compare schemas…** compares the schema of two SQL Server databases, or two schemas, and shows what differs: tables with their columns, keys, indexes, foreign keys and checks, and views, functions, stored procedures and triggers. It can then open a **sync script** that would make the target match the source. SQL Studio never runs that script. It opens in a new tab of the target connection, where you review it and run it yourself.

**What you'll learn**

- How to choose the two sides, including two schemas of one database.
- How to read the result tree, the diff and the summary.
- What the sync script contains, in which order, and why some statements are commented out.

**Prerequisites**

- One or two SQL Server or Azure SQL Database connections. The SQLite sample has no catalog views to compare.
- A login that can see the objects and their definitions, for example with `VIEW DEFINITION`. Objects you cannot see are not compared.

## Compare two schemas

1. Choose **Connection → Compare schemas…**. You can also find it in the [command palette](/editor/palette).
2. For **Source** and **Target**, choose a connection, a database and, optionally, a schema. Both sides start with the current connection and its database.
3. Choose **Compare**.

![Compare schemas with the development schema as source and the test schema as target](/screenshots/en/schema-compare.png)

Each side can be its own connection, server and database. To compare two schemas of one database, such as `dev` and `test`, choose the same database on both sides and type a schema for each. One schema name alone compares the schema of that name on both sides, and empty schema fields compare every schema.

| You want to compare | Source | Target |
| --- | --- | --- |
| Two databases on one server | Server · `Sales_Dev` | Server · `Sales_Test` |
| The same schema on two servers | Dev server · `Sales` · `dbo` | Test server · `Sales` · `dbo` |
| Two schemas of one database | Server · `Sales` · `dev` | Server · `Sales` · `test` |

When the schemas have different names, the source's names map to the target's. A view written as `dev.Orders` is compared, and scripted, as `test.Orders`, so only real differences show. **Swap sides** exchanges the source and the target.

### Reading never changes anything

SQL Studio reads each side with fixed queries on the catalog views, such as `sys.tables`, `sys.columns`, `sys.indexes` and `sys.sql_modules`. The database and schema names travel as parameters and are never written into the SQL. Each read is a plain `SELECT` that holds no transaction.

The sides are read one after the other, and each connection is busy only while its side is read, like any other request. A connection that is running something, or that has an open transaction, is not read: SQL Studio asks you to wait, or to commit or roll back first. **Cancel**, or **Esc**, stops the read.

## Read the result

The tree on the left groups objects by type: **Schemas**, **Tables**, **Views**, **Functions**, **Stored procedures** and **Triggers**. Each object shows its status:

| Mark | Status | The sync script |
| --- | --- | --- |
| **+** | **Only in source** | Creates it in the target. |
| **−** | **Only in target** | Drops it, commented out unless you include drops. |
| **≠** | **Different** | Changes it to match the source. |
| **=** | **Identical** | Leaves it alone. Hidden unless you tick **Show identical objects**. |

The summary under the tree counts each status.

Select an object to see its differences on the right. A table lists its changes first, such as **Column Name · changed · nvarchar(200) NOT NULL → nvarchar(100) NOT NULL**, marked **data loss** when applying it can lose data. Below, the object's script is shown as a diff: lines with **−** exist only in the target's script, lines with **+** only in the source's.

![The diff of a view whose definition differs between the two schemas](/screenshots/en/schema-compare-diff.png)

**↑** and **↓** move through the objects, and the mouse wheel scrolls the tree or the diff.

### What counts as a difference

| Object | Compared |
| --- | --- |
| Columns | Type with length, precision and scale, nullability, identity, computed definition and default. Column order is not compared. |
| Primary keys and unique constraints | Columns, order and clustering |
| Indexes | Key columns and their order, included columns, uniqueness, filter and kind |
| Foreign keys | Columns, referenced table and columns, and delete and update actions |
| Check constraints | Definition |
| Views, functions, procedures and triggers | Definition, ignoring differences in spacing and in the letter case of keywords |

Constraint names that SQL Server generated, such as `PK__Customers__3214EC07…`, differ between databases, so they are not compared: the constraints match by what they do. Names you chose are compared. In definitions, `CREATE`, `ALTER` and `CREATE OR ALTER` count as the same, and so do `select` and `SELECT`; a different identifier, string or comment is a difference. System objects are left out.

## Open the sync script

Choose **Open sync script**. The script opens in a new tab of the target connection, named `SchemaSync.sql`. Nothing runs.

![The sync script in a new tab, with its header and a drop commented out](/screenshots/en/schema-sync-script.png)

Its header says that it has not been run, where it applies, and to back up the target database before you run it on the target connection. It then switches to the target database with `USE`, and changes the target in an order that respects dependencies:

1. Views, functions, procedures and triggers that only the target has are dropped.
2. Foreign keys, indexes, checks, defaults and keys that change or go are dropped.
3. Tables that only the target has are dropped.
4. Columns are added, changed or dropped.
5. Missing schemas and tables are created, with their keys, defaults, checks and indexes.
6. New and changed keys, indexes, checks and defaults are created.
7. Foreign keys are created, once every table and key exists.
8. Views, functions, procedures and triggers are created with `CREATE OR ALTER`, each after the objects it uses.
9. Schemas that only the target has are dropped.

A column change that a key, index, check, default or foreign key depends on drops that object first and creates it again afterwards. Each statement is its own batch, separated by `GO`, and every name is bracket-quoted with `]` doubled, such as `[a]]b]`.

### Drops and data loss stay commented out

Statements that remove something or can lose data are written as comments, each with a reason:

```sql
-- WARNING: data loss. nvarchar(200) NOT NULL → nvarchar(100) NOT NULL can truncate values or fail.
-- Commented out. Tick Include drops to generate it.
-- ALTER TABLE [test].[Customers] ALTER COLUMN [Name] nvarchar(100) NOT NULL;
-- GO
```

| Statement | Why |
| --- | --- |
| `DROP TABLE` | Deletes the table's rows. **WARNING: data loss.** |
| `DROP COLUMN` | Deletes the column's values. **WARNING: data loss.** |
| A narrowing `ALTER COLUMN` | A shorter length, fewer digits or another type can truncate values or fail. **WARNING: data loss.** |
| `DROP VIEW`, `DROP PROCEDURE`, `DROP FUNCTION`, `DROP TRIGGER`, `DROP SCHEMA`, and drops of constraints and indexes only the target has | Removes something the source does not have. |

Tick **Include drops and changes that lose data** before **Open sync script** to write them as statements. Changes that lose data keep their **WARNING** line either way, and the header counts them.

A few changes are named in a comment instead of scripted: a different `IDENTITY`, which needs the table rebuilt, an index kind other than clustered or nonclustered rowstore, such as columnstore, XML or spatial, and a definition that is encrypted or not visible.

### Run it on purpose

The script is an ordinary editor tab. When you run it, it goes through the [T-SQL analysis](/editor/analysis) and, on a connection tagged **Production**, the [Production guard](/run/production), like any other script.

1. Read it from top to bottom. Uncomment only what you mean to apply.
2. Back up the target database.
3. Check the connection and database in the tab and the status bar: the script belongs to the target.
4. Consider running it inside a transaction, then **Commit** or **Roll back** from the **Open transaction** badge. See [Transactions](/run/transactions).

::: warning A schema sync is not a migration
The script changes structure, not data. It does not copy rows, convert values for a new type or rename anything: a renamed column shows as one column dropped and another added. Columns added as `NOT NULL` without a default fail on a table that has rows, and a column that becomes `NOT NULL` fails while it holds `NULL`. The script names these cases in comments.
:::

## Limits

| What | Limit |
| --- | --- |
| Objects per side | About 5,000 tables, views, functions, procedures and triggers. More: **choose one schema**. |
| Definitions per side | 32 MB of text |
| Each catalog query | 120 seconds |
| The sync script | 4 MiB, the editor's limit |

On Azure SQL Database, compare the connection's current database: it cannot read another database through the same connection. Graph, ledger, temporal and memory-optimized table options, permissions, users, synonyms, sequences, types and extended properties are not compared.

## Troubleshooting

| Message or problem | What it means |
| --- | --- |
| **Choose a SQL Server connection for both sides.** | A side has no connection, or only the sample is open. Connect to SQL Server first. |
| **The source and the target are the same.** | Both sides are the same server, database and schema. |
| **Wait for the running operation to finish on …** | That connection is busy. Wait, or press **Esc** in its tab. |
| **Commit or roll back the open transaction first on …** | Use the **Open transaction** badge on that connection. |
| **This scope has … objects.** | Choose one schema per side. |
| **Nothing to change: the target already matches the source.** | Every object is identical. |
| An object you expected is missing | Your login cannot see it, or it is a system object. |

## Next steps

- [Script objects](/explore/scripting) to script one object at a time.
- [Production guard](/run/production) and [Transactions](/run/transactions) before you run the script.
- [Security and privacy](/security#things-that-never-run-by-themselves) for what never runs by itself.
