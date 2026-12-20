---
title: Autocompletion
description: Get table, view, procedure, schema, column, keyword and function suggestions as you type or with Ctrl+Space, including the columns behind an alias.
---

# Autocompletion

SQL Studio suggests names at the caret: tables and views after `FROM`, procedures after `EXEC`, and the columns of a table after its alias and a dot. Suggestions come from the connection's loaded catalog and from a read-only metadata lookup. Accepting a suggestion only inserts text and never runs anything.

**What you'll learn**

- When the suggestion list opens by itself and when to press **Ctrl+Space**.
- How SQL Studio finds the table behind an alias.
- How names are quoted when they are inserted.
- How column lists are loaded and cached, and what autocompletion doesn't cover.

## Open the list

| How | When |
| --- | --- |
| **Ctrl+Space** | Anywhere in the editor, outside strings and comments. Offers everything that fits the position, including keywords and common functions. |
| Type `.` after a name | Opens the columns of the table or alias, or the objects of a schema. |
| Type a name after `FROM`, `JOIN`, `UPDATE`, `INTO`, `USING` or `APPLY`, or after a comma in a `FROM` list | Opens tables and views. |
| Type a name after `EXEC` or `EXECUTE` | Opens stored procedures. |

In other places the list doesn't open by itself; press **Ctrl+Space** there.

![The suggestion list after typing FROM S on the local sample, offering the Sales view and other names tagged by kind](/screenshots/en/completion-tables.png)

## Choose a suggestion

| Keys | Action |
| --- | --- |
| **Up** / **Down** | Move through the list. It wraps around at either end. |
| **Page Up** / **Page Down** | Move eight rows. |
| **Enter** or **Tab** | Insert the selected name. |
| **Esc** | Close the list. It doesn't reopen by itself at the same spot. |
| Mouse click | Insert the clicked name. |

The list shows eight rows at a time and up to 200 suggestions. Each row has a tag: **column**, **table**, **view**, **proc**, **schema**, **function**, **keyword** or **snippet**. When the list is wide enough, the right side shows the schema of an object or the data type of a column.

**Esc** closes the list before it does anything else, so it never cancels a query while the list is open. With the list closed, **Tab** and **Enter** work as usual. **Ctrl+Enter** always runs the script, even with the list open.

### How suggestions are ordered

1. Names that **start** with what you typed come first, then names that **contain** it. Case is ignored.
2. Within each group, columns come first, then tables, views, procedures, schemas, functions, keywords and snippets.
3. Names of the same kind are sorted alphabetically.

Typing `ord` offers `OrderDate` (a column) before `ORDER` (a keyword) and both before `CustomerOrders` (a table that only contains `ord`).

### Snippets in the list

Where any word may go, the list also offers [snippets](/editor/snippets) whose prefix matches what you typed, tagged **snippet**, with their title on the right. They come after names and keywords that start the same way, so `upd` and **Enter** still give `UPDATE`. Choose the snippet to insert its template and select its first placeholder. After `FROM`, `EXEC`, a `.` or an opening `[` or `"`, the list keeps to names and offers no snippets.

## Columns behind an alias

After `alias.` or `table.`, SQL Studio reads the `FROM` and `JOIN` clauses of the current batch to find which table the qualifier refers to, then lists that table's columns.

![The suggestion list after the alias s and a dot, listing the columns of the Sales view](/screenshots/en/completion-columns.png)

Try it on the local sample. Type the `FROM` clause first, then go back and type `c.` after `SELECT`:

```sql
SELECT c.
FROM Customers AS c
JOIN Orders AS o ON o.CustomerId = c.Id;
```

The list offers `Id`, `Name` and `City`. Replace `c.` with `o.` and it offers the six columns of `Orders`.

On SQL Server it works the same way, with schemas and bracketed names:

```sql
SELECT o.OrderDate, l.
FROM sales.Orders AS o
JOIN [dbo].[Order Lines] AS l ON l.OrderId = o.Id;
```

What the resolver understands:

- `AS` is optional: `FROM dbo.Orders o` works.
- Bracketed and double-quoted names, such as `[Order Lines]` and `"Order Lines"`.
- Two-part names (`schema.table`) and three-part names in the current database, such as `Shop.dbo.Orders` or `Shop..Orders`. The database name matches without regard to case, brackets or quotes.
- Comma lists after `FROM`, such as `FROM Orders o, Customers c`.
- `UPDATE … FROM`, `MERGE … USING` and `CROSS APPLY` sources.
- A table name used as its own qualifier: `Orders.` lists the columns of `Orders`.
- Names inside strings and comments are ignored.
- Only the current batch counts. Aliases defined in another batch, past a `GO` line, are not used.
- If two sources in the batch use the same alias, the one nearest the caret wins.

A table without a schema is looked up in the catalog. If it isn't found, SQL Studio assumes `dbo` on SQL Server and `main` on the sample.

## How names are inserted

SQL Studio quotes a name only when it has to: when it isn't a regular identifier or it is a reserved word.

| Name in the catalog | Inserted on SQL Server | Inserted on the sample |
| --- | --- | --- |
| `Orders` | `Orders` | `Orders` |
| `Order Date` | `[Order Date]` | `"Order Date"` |
| `select` | `[select]` | `"select"` |
| `1st` | `[1st]` | `"1st"` |
| `a]b` | `[a]]b]` | `"a]b"` |

On SQL Server, a table chosen after `FROM` or `JOIN` is inserted with its schema, such as `dbo.Orders`. After `schema.` only the object name is inserted. If you start a name with `[` or `"`, the suggestion is inserted as one complete quoted name.

## How column lists are loaded

Tables, views and procedures come from the catalog that SQL Studio loads when it connects. Column lists are fetched on demand:

- SQL Studio runs a read-only metadata query with fixed SQL and the names as parameters: `sys.all_columns` on SQL Server, which also covers system views such as `sys.objects`, and `pragma_table_info` on the sample.
- It runs the lookup only while the connection is idle, one object at a time. Meanwhile the list says **Loading columns…**.
- While a query runs, only columns that are already loaded appear, and the list says **More columns appear when the connection is idle.**
- If you start a script during a lookup, the lookup stops and your script starts right after it. On a Production connection, the script still goes through the [Production check](/run/production).
- Results are cached per connection, database and object. **Connection → Refresh catalog**, a database switch and a reconnect clear the cache.
- A lookup that fails caches an empty list for that object until the next refresh.
- Column lists stay on this computer.

::: tip After a schema change
Created a table or added a column? Choose **Connection → Refresh catalog** so that both Object Explorer and autocompletion see it.
:::

## Limitations

| Not suggested | Why or what to do |
| --- | --- |
| Columns of temporary tables (`#t`) and table variables (`@t`) | They have no catalog entry. |
| Columns of common table expressions and derived tables (`FROM (SELECT …) AS x`) | The resolver only follows table and view names. |
| Objects created earlier in the same script | The catalog doesn't have them until you run the script and refresh the catalog. |
| Columns of objects in other databases or on linked servers, and the tables after `FROM Archive.dbo.` | The catalog and the column lookups describe only the connection's current database. SQL Studio offers nothing for `Archive.dbo.Orders` rather than the columns of `dbo.Orders` in the current database. Switch to that database to get its names. |
| Procedure parameters | Only procedure names are suggested. |
| Anything inside strings or comments | The list doesn't open there. |

In very long scripts, SQL Studio reads only the lines within about 256 KiB of the caret to find aliases, so typing stays fast. Suggestions don't check syntax; the server does when you run the script.

## Next steps

- [Formatting and line editing](/editor/formatting)
- [Find and replace](/editor/find-replace)
- Tutorial: [Write joins with autocompletion](/tutorials/joins-autocomplete)
