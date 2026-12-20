---
title: Write joins with autocompletion
description: An intermediate tutorial. Write a three-table JOIN with table and column suggestions, lay it out with Format SQL, break it on purpose and jump to the failing line, then rename a column with find and replace.
---

# Write joins with autocompletion

<Badge type="warning" text="Intermediate" /> · 25 minutes

You write a three-table `JOIN` almost without typing a full name, let **Format SQL** lay it out, introduce two errors on purpose and fix them with **Go to line**, and finally rename a column everywhere with find and replace.

| | |
| --- | --- |
| **You need** | The LocalDB connection and the `SqlStudioPractice` database from [Connect to LocalDB](/tutorials/localdb). Any test SQL Server with those tables works too. |
| **You will have** | A formatted revenue report over `Orders`, `Customers` and `Products`, and the habit of letting SQL Studio complete names and point at errors. |
| **Engine** | SQL Server. Autocompletion also works on the SQLite sample, but **Format SQL** and **Go to line** in **Messages** need SQL Server. |

## How suggestions work

| Where the caret is | What the list offers |
| --- | --- |
| After `FROM`, `JOIN`, `UPDATE`, `INTO`, `USING`, `APPLY` or a comma in a `FROM` list | Tables and views of the active database, inserted as `schema.name`, then schema names |
| After `EXEC` or `EXECUTE` | Stored procedures |
| After `alias.` or `table.` | The columns of that object, with their data types |
| After `schema.` | The objects of that schema |
| Anywhere else, with **Ctrl+Space** | Columns of the objects in the batch's `FROM` and `JOIN` clauses, tables and views, common functions and keywords |

Names that start with what you typed come first, then names that contain it, ignoring case. Use **Up** and **Down** to choose, **Enter** or **Tab** to insert and **Esc** to close the list. Accepting a suggestion only inserts text and never runs anything.

## Step 1: Open a tab on the practice database

1. In Object Explorer, double-click the `(localdb)\MSSQLLocalDB` server if it is not connected.
2. Open the toolbar database selector and choose `SqlStudioPractice`, or click the database name in the tree.
3. Press **Ctrl+N** for a new tab.

**You should see** `SqlStudioPractice` in the database selector. Table suggestions come from the catalog of this database.

## Step 2: Complete a table after FROM

Type:

```sql
SELECT *
FROM Or
```

As you type `Or` after `FROM`, the suggestion list opens. **You should see** `Orders` marked as a **table**, with `dbo` as its schema.

![The suggestion list after FROM, with the views and tables of the database and their kind](/screenshots/en/completion-tables.png)

Press **Enter**. SQL Studio inserts `dbo.Orders`. Finish the line so it reads:

```sql
SELECT *
FROM dbo.Orders AS o
```

::: tip Names that need brackets
A name that needs quoting, such as one with a space, is inserted in brackets: `[dbo].[Order Lines]`. On the SQLite sample, names are inserted without a schema, and in double quotes when needed.
:::

## Step 3: Add the joins with column suggestions

Continue on the next line:

```sql
JOIN Cu
```

Accept `dbo.Customers`, type ` AS c ON c.` and stop after the dot.

**You should see** the columns of `Customers` in alphabetical order, `City`, `CustomerId` and `Name`, each marked **column** and followed by its data type. The first time you ask for an object's columns, the list shows **Loading columns…** for a moment while SQL Studio reads them.

![The column list after an alias and a dot, each column with its data type](/screenshots/en/completion-columns.png)

Pick `CustomerId`, type ` = o.` and pick `CustomerId` again from the `Orders` columns. Add the `Products` join the same way. Your `FROM` clause now reads:

```sql
SELECT *
FROM dbo.Orders AS o
JOIN dbo.Customers AS c ON c.CustomerId = o.CustomerId
JOIN dbo.Products  AS p ON p.ProductId  = o.ProductId
```

::: info Where column lists come from
SQL Studio reads the `FROM` and `JOIN` clauses of the current batch, including bracketed and quoted names, to know what `c` and `o` stand for. It gets the columns with a fixed, read-only metadata query on `sys.all_columns`, only while the connection is idle, and keeps them per connection, database and object until **Refresh catalog** or a database change. Temporary tables and table variables have no column suggestions.
:::

## Step 4: Fill in the SELECT list

Replace `*` with the report columns. The aliases work before they are declared, because SQL Studio reads the whole batch:

1. Type `c.` and pick `City`.
2. Type `, COUNT(*) AS Orders, SUM(o.` and pick `Quantity`, then type ` * p.` and pick `Price`.

Finish the query:

```sql
SELECT c.City, COUNT(*) AS Orders, SUM(o.Quantity * p.Price) AS Revenue
FROM dbo.Orders AS o
JOIN dbo.Customers AS c ON c.CustomerId = o.CustomerId
JOIN dbo.Products  AS p ON p.ProductId  = o.ProductId
WHERE o.Status = N'Delivered'
GROUP BY c.City
ORDER BY Revenue DESC, c.City;
```

Press **F5**. **You should see** five cities, from Querétaro (`82788.00`) to León (`6598.80`).

::: tip Ask for suggestions anywhere
Press **Ctrl+Space** in the `WHERE` clause after `o.St`: the list narrows to `Status`. With nothing typed, **Ctrl+Space** offers columns of every joined object, then tables, functions and keywords.
:::

## Step 5: Format the query

Paste this version, written on four lines in lowercase, into a new tab:

```sql
select c.City, count(*) as Orders, sum(o.Quantity * p.Price) as Revenue
from dbo.Orders as o join dbo.Customers as c on c.CustomerId = o.CustomerId
join dbo.Products as p on p.ProductId = o.ProductId
where o.Status = N'Delivered' group by c.City order by Revenue desc, c.City;
```

![A query before Format SQL](/screenshots/en/format-before.png)

Press **Ctrl+Shift+F** (**Edit → Format SQL**). **You should see** **SQL formatted** in the status bar and this layout:

```sql
SELECT c.City,
       count(*) AS Orders,
       sum(o.Quantity * p.Price) AS Revenue
FROM dbo.Orders AS o
     JOIN
     dbo.Customers AS c
     ON c.CustomerId = o.CustomerId
     JOIN
     dbo.Products AS p
     ON p.ProductId = o.ProductId
WHERE o.Status = N'Delivered'
GROUP BY c.City
ORDER BY Revenue DESC, c.City;
```

![The same query after Format SQL, with uppercase keywords and one clause per line](/screenshots/en/format-after.png)

Keywords became uppercase and each clause has its own line, indented by four spaces. Identifiers, literals such as `N'Delivered'` and function names such as `count` and `sum` keep the case you typed: Format SQL changes only whitespace and keyword case. One **Ctrl+Z** undoes the whole format.

::: warning Batches with comments stay as typed
The T-SQL parser drops comments, so SQL Studio leaves any batch that contains a comment exactly as typed and says so: **Nothing to change · 1 batch with comments left as typed**. Move the comment to its own batch, after a `GO` line, if you want the rest formatted.
:::

## Step 6: Break the syntax and let Format SQL find it

In the formatted tab, change `WHERE` to `WHER` and press **Ctrl+Shift+F** again.

**You should see** the script unchanged and this message in the status bar:

```text
Syntax error · line 11: Expected WINDOW but encountered WHER instead.
```

The parser read `WHER` as a word it did not expect at that point of a `SELECT`. The wording comes from SQL Server's T-SQL parser, but the line number is what matters: line 11 is the broken `WHERE`. Format SQL never runs the script: it only parses it.

Fix `WHERE` before you continue.

## Step 7: Break a column name and jump to it with Go to line

Now introduce an error that only the server can detect. In the `SELECT` list, change `c.City` on line 1 to `c.Cty`, and press **F5**.

**You should see** the **Messages** tab with:

```text
SQL Server · 207 ·  line 1
Invalid column name 'Cty'.
Operation failed
```

and a **Go to line 1** button at the top right of **Messages**.

![Messages showing SQL Server error 207 and the Go to line button](/screenshots/en/error-go-to-line.png)

Click **Go to line 1**. The cursor moves to line 1 of the editor, where you can fix `c.Cty`.

::: info How the line is counted
SQL Server reports the line inside the batch it ran. SQL Studio adds the line where that batch starts, so the button points at the right line of the whole script, also after `GO`. When you run a selection, the line counts from the selection's first line. Errors inside a stored procedure, or inside dynamic SQL run by `EXEC (…)` or `sp_executesql`, count lines of that other text and have no button.
:::

To move to any line yourself, press **Ctrl+G** (**Edit → Go to line…**). The dialog names the tab and its line range, such as `1–13`. Type a number and press **Enter** or click **Go**. A number beyond the script goes to its first or last line.

![The Go to line dialog with a line number](/screenshots/en/go-to-line.png)

Fix the column name and run the query again before the next step.

## Step 8: Find every use of a column

Suppose the report should group by customer name instead of city. First, find every `City`:

1. Press **Ctrl+F**. A bar opens over the editor. If you select text on one line first, it becomes the search.
2. Type `City`.

**You should see** every match highlighted and a counter. When the selection is on a match the counter reads **1 of 3**, otherwise **3 matches**.

![The find bar over the editor, with every match highlighted and the 1 of 3 counter](/screenshots/en/find-bar.png)

| Key or button | Action |
| --- | --- |
| **Enter** or **F3** | Next match |
| **Shift+Enter** or **Shift+F3** | Previous match |
| **Aa** | Match case. Searches ignore case by default, including accented letters such as Ñ and É. |
| **ab** | Whole words only, so `City` never matches inside a longer name such as `CityCode` |
| **Esc** | Close the bar and return to the editor |

## Step 9: Replace the column name

1. Press **Ctrl+H**. A **Replace** field appears under **Find**.
2. Turn on **ab** for whole words.
3. Type `Name` in **Replace**.
4. Click **Replace** to change the selected match and move to the next one, or **Replace all** to change all of them.

![The find and replace bar with the Find and Replace fields and the Replace and Replace all buttons](/screenshots/en/replace-bar.png)

After **Replace all**, **You should see** **3 replacements** in the status bar and this query:

```sql
SELECT c.Name,
       count(*) AS Orders,
       sum(o.Quantity * p.Price) AS Revenue
FROM dbo.Orders AS o
     JOIN
     dbo.Customers AS c
     ON c.CustomerId = o.CustomerId
     JOIN
     dbo.Products AS p
     ON p.ProductId = o.ProductId
WHERE o.Status = N'Delivered'
GROUP BY c.Name
ORDER BY Revenue DESC, c.Name;
```

**Replace all** is a single undo step: one **Ctrl+Z** brings all three `City` back. Press **F5** to see revenue per customer.

## Common mistakes

| Symptom | Cause and fix |
| --- | --- |
| No suggestions after `FROM` | The catalog is empty or out of date. Check the database selector, then choose **Connection → Refresh catalog**. |
| No columns after `c.` | `c` is not declared in a `FROM` or `JOIN` of the same batch, or it is a `#temp` table. Check the alias, and remember that `GO` starts a new batch. |
| The list shows only some columns | The connection was busy, so only columns already loaded appear. They complete once the connection is idle. |
| **Tab** inserted a suggestion instead of indenting | The list was open. Press **Esc** first, then **Tab**. |
| **Format SQL** left the script as typed on the sample | Format SQL reads T-SQL only. The SQLite sample keeps its script as typed. |
| No **Go to line** button | The error came from a procedure or dynamic SQL, or the connection is the SQLite sample. |

## Next steps

- [Autocompletion](/editor/autocomplete), [Format SQL](/editor/formatting) and [Find, replace and go to line](/editor/find-replace) describe each feature in full.
- [Batches and transactions](/tutorials/batches-transactions) shows how `GO` splits a script and how errors in later batches are counted.
