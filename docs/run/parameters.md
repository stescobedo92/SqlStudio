---
title: Query parameters
description: Run a script that uses @variables it never declares. SQL Studio asks for a type and a value for each one, checks them, and sends them to the server as real parameters, never as SQL text.
---

# Query parameters

A script can use `@variables` without declaring them, the way a stored procedure uses its parameters. When you run such a script, SQL Studio asks for a type and a value for each variable, checks the values, and sends them to the server as real parameters. A value never becomes part of the SQL text.

**What you'll learn**

- Which variables SQL Studio asks for, and which it leaves alone.
- How it suggests a type.
- How the values reach the server, and where they are kept.
- How parameters work with the run gate, the Production guard, Export all rows, the query history and transactions.

## Run a script with parameters

1. Write a script that uses variables it doesn't declare. The screenshots run this one on LocalDB, over temporary `#Orders` and `#Customers` tables that an earlier script of the same session created:

   ```sql
   -- Best customers for one order status since a date
   SELECT TOP (@top) c.Name, c.City, COUNT(*) AS Orders, SUM(o.Total) AS Revenue
   FROM #Orders AS o
   JOIN #Customers AS c ON c.Id = o.CustomerId
   WHERE o.Status = @status
     AND o.OrderDate >= @since
     AND (@city IS NULL OR c.City = @city)
   GROUP BY c.Name, c.City
   ORDER BY Revenue DESC;
   ```

2. Press **F5**, **Ctrl+Enter** or **Execute**. On SQL Server the status bar says **Looking for parameters…** for a moment while SQL Studio reads the script.
3. **Query parameters** opens with one row per variable, in the order the script uses them. Nothing has run yet.
4. For each variable, check the **Type**, type a **Value**, or check **NULL**.
5. Click **Run** or press **Enter**.

![The Query parameters dialog with @top, @status, @since and @city, their types, values and a NULL](/screenshots/en/parameters-dialog.png)

The run then takes the normal path: on SQL Server the [run gate](/run/production#update-or-delete-without-where), on Production the [Production guard](/run/production), the [query history](/run/history) and the [transaction](/run/transactions) check, exactly as for any script.

![The results of the run with the five best customers](/screenshots/en/parameters-result.png)

**Cancel** or **Esc** closes the dialog and runs nothing. The status bar says **Nothing ran.**

### Keys in the dialog

| Key | Action |
| --- | --- |
| **Tab** / **Shift+Tab** | Next or previous field: the type, the value and **NULL** of each row |
| **Up** / **Down** on a type | Step through the types of the list |
| **Up** / **Down** elsewhere | Previous or next row |
| **Space** on **NULL** | Check or clear **NULL** |
| **Enter** | **Run**. With the type list open, choose the highlighted type. |
| **Esc** | Close the type list, or **Cancel** |
| **Ctrl+A**, **Ctrl+C**, **Ctrl+X**, **Ctrl+V** | Select, copy, cut and paste in the field |

The chevron beside a type opens the list of types. Typing in a value clears **NULL**.

## Which variables it asks for

### On SQL Server and Azure SQL

A separate parser process, the one that the Production guard and **Format SQL** use, reads each batch with Microsoft's T-SQL parser. It has no database connection and never runs anything. It lists the variables that each batch uses without declaring them, and it leaves alone:

- `@@` functions such as `@@ROWCOUNT` and `@@SPID`,
- variables that the same batch declares with `DECLARE`, wherever the declaration is, including table variables,
- parameters and variables of a `CREATE` or `ALTER` `PROCEDURE`, `FUNCTION` or `TRIGGER` in the script,
- table variables in `FROM`, `INSERT INTO` and similar places,
- procedure parameter names in `EXEC dbo.Report @year = …`, where only the value after `=` counts,
- text in string literals, comments and quoted names, including the SQL inside an `sp_executesql` string.

A variable lives only in its batch. One declared before a `GO` and used after it is asked for in the later batch:

```sql
DECLARE @limit int = 10;          -- declared in batch 1
SELECT TOP (@limit) * FROM dbo.t; -- not asked
GO
SELECT @limit;                    -- asked: batch 2 never declares it
```

When the parser can't read the script, for example because of a syntax error, SQL Studio runs it as typed, and SQL Server reports the problem as usual.

### On the SQLite sample

SQLite has no `DECLARE`, so every `@name` outside strings, comments and quoted names is a parameter. Names compare exactly, as SQLite binds them: `@City` and `@city` are two parameters.

```sql
SELECT Customer, City, Total
FROM Sales
WHERE City = @city AND Total >= @min
ORDER BY Total DESC
LIMIT @n;
```

## The suggested type

Each type comes from the first of these that applies. **from …** under the name says where it came from.

1. The type and value you gave the same variable earlier in this tab.
2. What the script itself says:
   - a column of a table that the script creates with `CREATE TABLE` or `DECLARE @t TABLE`, when the variable is compared with it, assigned to it with `UPDATE … SET`, or inserted into it with an `INSERT` column list,
   - a literal the variable is compared with: `5` gives `int`, `3000000000` gives `bigint`, `1.5` gives `decimal(18,2)`, `'2026-12-01'` gives `date`, `N'x'` gives `nvarchar(4000)`,
   - `TOP`, `OFFSET`, `FETCH` and, on the sample, `LIMIT` give `int`. `LIKE` gives text.
3. A column of a table or view in the catalog, when the variable is compared with it. SQL Studio reads the column types with the same fixed metadata lookup as [autocompletion](/editor/autocomplete), one object at a time, while the connection is idle. A temporary table has no catalog entry.
4. Otherwise `nvarchar(4000)`, the size that ADO.NET itself declares for text, so any value fits.

The dialog offers nine types. Type another size or precision in the field when you need it, such as `varchar(12)` or `decimal(10,2)`.

| Type | Accepted value |
| --- | --- |
| `int` | A whole number from -2147483648 to 2147483647 |
| `bigint` | A whole number from -9223372036854775808 to 9223372036854775807 |
| `decimal(p,s)` | Up to `p - s` digits before the point and `s` after it, such as `-1234.50`. `numeric(p,s)` means the same. Precision 1 to 38. |
| `nvarchar(n)` | Up to `n` characters (UTF-16 code units), `n` from 1 to 4000, or `nvarchar(max)` |
| `varchar(n)` | Up to `n` characters, `n` from 1 to 8000, or `varchar(max)` |
| `date` | `YYYY-MM-DD`, a real calendar day |
| `datetime2` | `YYYY-MM-DD`, `YYYY-MM-DD HH:MM`, `YYYY-MM-DD HH:MM:SS` or with up to seven decimals, with a space or `T` before the time |
| `bit` | `1`, `0`, `true` or `false` |
| `uniqueidentifier` | `6F9619FF-8B86-D011-B42D-00C04FC964FF`, optionally in braces |

## Values are checked before anything runs

**Run** checks every value against its type. The first one that doesn't fit stays in the dialog with the reason in red, such as **@n: Enter a whole number from -2147483648 to 2147483647.**, and nothing runs. The driver checks every value again before the first batch starts, so a script never runs halfway because of a value.

- A text value goes exactly as typed, spaces included. Other values ignore spaces around them.
- **NULL** sends `NULL` with the chosen type.
- A value is one line, up to 64 KiB.

## How the values reach the server

The values travel to the driver beside the SQL, never inside it. The driver adds them as parameters to the command of each batch that uses them. Batches that don't use a variable run as usual.

- **SQL Server and Azure SQL:** each value is a `SqlParameter` with its type, length, precision and scale. SqlClient sends a batch with parameters through `sp_executesql`, which keeps the SQL text and the values apart. A value such as `'; DROP TABLE x; --` reaches the server as text in a parameter, never as SQL.
- **The SQLite sample:** each value is a `SqliteParameter` with the `@name`. Whole numbers and `bit` go as integers, `decimal` as a real number, and dates, `uniqueidentifier` and text as text.

::: warning A batch with parameters runs through sp_executesql
On SQL Server, a temporary table that such a batch creates disappears when the batch ends, and a `USE` or a `SET` option inside it lasts only until then. Create temporary tables, change databases and set options in a batch without parameters, before a `GO`. Temporary tables that already exist in the session work as usual.
:::

## Where the values are kept

- In the tab, in memory, until SQL Studio closes. The next run of the tab fills the dialog with them. They are never written to disk.
- The [query history](/run/history) records the SQL as you wrote it, with the `@names`, never the values.
- No value goes to an AI provider. [Explain with assistant](/ai/explain-error) attaches the SQL with its `@names`.

## With the run gate and the Production guard

The dialog comes first. Then, on SQL Server and Azure SQL, the [run gate](/run/production#update-or-delete-without-where) reads the batches, and on a connection tagged **Production** the [Production guard](/run/production) checks them after it. Both read only the SQL text, so a parameter never makes a script safe or read-only, nor the other way round:

- `SELECT Name FROM dbo.People WHERE Id = @id;` runs at once.
- `UPDATE dbo.People SET Name = @name WHERE Id = @id;` asks **Run on Production?** first.
- `UPDATE dbo.People SET Active = @active;` asks **Run without WHERE?**, then, on Production, **Run on Production?**.

The run that passes both executes exactly the batches they checked, on the tab you ran it from, with the values you gave. **Cancel** in either question runs nothing and drops the values of that run. The dialog still remembers them for the tab. A run that the gate or the guard drops without asking, because another dialog was open, leaves no values behind either: the next run always brings its own.

## Export all rows and Refresh

- **Export all rows** of a script with parameters opens the dialog first. The export waits with its run, writes only the rows that your values select, and the values go to the server as parameters, as for **Execute**. **Cancel** in the dialog ends both: nothing runs and no file is written. See [Export all rows](/run/export).
- **Refresh** after [editing the grid](/run/edit-data) runs the query that loaded the grid again, so it opens the dialog again, filled with the values you gave last. It never reuses them without asking.

## Limitations

- An estimated plan (**Ctrl+L**) doesn't ask for parameters. Declare the variables in the script to see its plan.
- Values only go in. A `SET @x = …` or `SELECT @x = …` on a parameter doesn't come back to the dialog.
- Up to 100 parameters per run.
- Table previews, Agent reads and other queries that SQL Studio generates never use parameters.

## Troubleshooting

| Problem | What to do |
| --- | --- |
| The dialog doesn't open, and SQL Server says **Must declare the scalar variable** | The parser couldn't read the script. Fix the syntax error that SQL Server reports, or declare the variable. |
| **Checking the script. Try again in a moment.** | The parser was busy formatting or checking another script. Press **F5** again. |
| A temporary table vanished after a batch with parameters | Create it in a batch without parameters. See the warning above. |
| The suggested type is `nvarchar(4000)` | Nothing told SQL Studio the type. Choose one from the list, especially for numbers and dates, so the server compares values of the same type. |
| **Nothing ran: the tab changed or a dialog opened. Run again.** | Another tab or dialog took over while SQL Studio read the script. Press **F5** again. |

## Next steps

- [The Production guard](/run/production)
- [Query history](/run/history)
- [Security and privacy](/security#query-parameters)
