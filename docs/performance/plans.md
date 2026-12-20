---
title: Execution plans
description: Display the estimated plan of a script without running it (Ctrl+L), capture actual plans of a tab's runs (Ctrl+M), read the Plan tab column by column, act on its warnings and save plans as .sqlplan.
---

# Execution plans

An execution plan shows how SQL Server runs a query: which indexes it reads, how it joins tables, how many rows it expects at each step and where the cost goes. SQL Studio shows two kinds of plans in the **Plan** tab beside **Messages**:

| Plan | Shortcut | Runs your SQL? | Production confirmation | Query history |
| --- | --- | --- | --- | --- |
| **Estimated** | **Ctrl+L** (**Query → Display estimated plan**) | No. SQL Server compiles it only. | Not needed | Not recorded |
| **Actual** | **Ctrl+M** (**Query → Include actual plan**), then **F5** | Yes. It is an ordinary run. | Applies | Recorded |

**Prerequisites**

- A connection to SQL Server or Azure SQL Database. The SQLite sample has no execution plans: its **Plan** tab says *Execution plans need SQL Server*.
- Per Microsoft's documentation, the `SHOWPLAN` permission in every database the query references, plus the permissions to run the statements themselves.

![The Plan tab showing an estimated plan with its operators, estimates and warnings](/screenshots/en/plan-estimated.png)

## A practice database

The examples on this page use two tables with enough rows for SQL Server to make real choices. Create a test database first (for example `PlanLab`, see [Create databases](/explore/databases)), make it active, and run this script once with **F5**. Never run it on a production server.

```sql
CREATE TABLE dbo.Customers (
    CustomerId int IDENTITY(1, 1) NOT NULL CONSTRAINT PK_Customers PRIMARY KEY,
    Name nvarchar(100) NOT NULL,
    City nvarchar(60) NOT NULL,
    Code varchar(20) NOT NULL
);

CREATE TABLE dbo.Orders (
    OrderId int IDENTITY(1, 1) NOT NULL CONSTRAINT PK_Orders PRIMARY KEY,
    CustomerId int NOT NULL CONSTRAINT FK_Orders_Customers REFERENCES dbo.Customers (CustomerId),
    OrderDate date NOT NULL,
    Total decimal(12, 2) NOT NULL
);
GO

WITH n AS (
    SELECT TOP (2000) ROW_NUMBER() OVER (ORDER BY (SELECT NULL)) AS i
    FROM sys.all_columns AS a CROSS JOIN sys.all_columns AS b
)
INSERT INTO dbo.Customers (Name, City, Code)
SELECT CONCAT(N'Customer ', i),
       CHOOSE(CAST(i % 5 AS int) + 1, N'Monterrey', N'Puebla', N'Mérida', N'León', N'Toluca'),
       CONCAT('C-', RIGHT(CONCAT('0000', i), 5))
FROM n;

WITH n AS (
    SELECT TOP (200000) ROW_NUMBER() OVER (ORDER BY (SELECT NULL)) AS i
    FROM sys.all_columns AS a CROSS JOIN sys.all_columns AS b
)
INSERT INTO dbo.Orders (CustomerId, OrderDate, Total)
SELECT CAST(i % 2000 AS int) + 1,
       DATEADD(day, -CAST(i % 730 AS int), CAST('2026-12-01' AS date)),
       CAST(i % 500 AS decimal(12, 2)) * 3.75 + 10
FROM n;
GO
```

Then choose **Connection → Refresh catalog** so the tables appear in Object Explorer.

## Estimated plans (Ctrl+L)

1. Write or select the SQL you want to examine. With a selection, only the selection counts. Otherwise the whole script does.
2. Press **Ctrl+L**, or choose **Query → Display estimated plan**.
3. The **Plan** tab opens. The status bar says **Estimated plan ready · nothing was executed**.

### Why an estimated plan runs nothing

SQL Server has a session option, `SET SHOWPLAN_XML ON`. While it is on, the server compiles each statement it receives and returns its plan as XML **without executing it**. The option stays on until a statement turns it off. That last part is the risk: if your script contained `SET SHOWPLAN_XML OFF`, everything after it would run for real.

SQL Studio therefore checks the whole script before it touches your session:

1. **It splits the script at `GO`** and parses every batch with the T-SQL parser on your computer. Nothing is sent to the server during this step.
2. **It refuses the script** if any batch does not parse, or if any statement changes `SHOWPLAN_ALL`, `SHOWPLAN_TEXT`, `SHOWPLAN_XML`, `STATISTICS XML`, `STATISTICS PROFILE`, `NOEXEC`, `PARSEONLY` or `FMTONLY`. The check finds these statements anywhere, also inside an `IF`, a `TRY` block, a loop or the body of a `CREATE PROCEDURE`. Comments and string literals that merely contain those words are fine.
3. **It turns plan mode on in its own command**: `SET SHOWPLAN_XML ON;` is sent alone, never mixed with your text.
4. **It sends each batch once.** A count such as `GO 3` is ignored, because the plan is the same. Each batch has a 60-second limit. Under plan mode a batch may return only plans: if the server returned rows instead, SQL Studio would stop with *The server returned rows instead of a plan*.
5. **It turns plan mode off** with `SET SHOWPLAN_XML OFF;` in a `finally` step, so it also happens after an error or after you press **Esc**. Only then does it read `@@TRANCOUNT`.
6. **If it cannot turn plan mode off**, it closes the session instead of leaving it in plan mode, with the message *SQL Studio could not turn SHOWPLAN_XML off, so it closed the session. Reconnect to continue.*

Because nothing executes, an estimated plan needs no **Run on Production** confirmation and is not recorded in the [query history](/run/history).

### When SQL Studio refuses a script

A refused script reports the line in **Messages**, with **Go to line**, and nothing reaches the server. For example, this script tries to switch plan mode off halfway:

```sql
SELECT COUNT_BIG(*) FROM dbo.Orders;
GO
SET SHOWPLAN_XML OFF;
GO
DELETE FROM dbo.Orders;
```

**Ctrl+L** answers with:

```text
Estimated plan refused · line 3
The script changes SHOWPLAN_XML, which could make later batches run. Remove that
statement: SQL Studio turns SHOWPLAN_XML on and off itself. Nothing was sent to the server.
```

A script with a syntax error is refused the same way, with **Syntax error · line N**, the parser's message and *The estimated plan needs a script that parses. Nothing was sent to the server.*

::: info Objects the script would create
In plan mode nothing runs, so a table that the script creates does not exist yet. A later statement that uses it can fail to compile, for example with `Invalid object name '#Work'`. Create the object first, or examine the statements separately.
:::

## Actual plans (Ctrl+M)

An actual plan comes from a real run, with the number of rows each operator produced.

1. Press **Ctrl+M**, or choose **Query → Include actual plan**. The menu item shows a check mark and the status bar says **Actual plan on: runs in this tab also return their plans**. The setting belongs to this tab only.
2. Run the query with **F5**, **Ctrl+Enter** or **Execute**.
3. Results appear as usual. The plans move out of the result sets into the **Plan** tab. If the run returned no result sets, the **Plan** tab opens by itself.
4. Press **Ctrl+M** again to stop including plans (**Actual plan off**).

![The Plan tab of an actual plan, with estimated and actual rows side by side](/screenshots/en/plan-actual.png)

::: warning An actual plan is a real run
With **Include actual plan** on, your script executes completely: inserts insert and deletes delete. It goes through the [Production guard](/run/production), is recorded in the [query history](/run/history), and SQL Studio reads `@@TRANCOUNT` afterwards like after any run. Use **Ctrl+L** when you only want to look.
:::

Around the run, SQL Studio sends `SET STATISTICS XML ON;` before your batches and `SET STATISTICS XML OFF;` after them, each in its own command, also after an error or a cancellation. If the last statement fails, SQL Studio closes the session rather than leave it capturing plans, and you reconnect.

An estimated plan returns one plan per batch. An actual plan returns one plan per statement that ran, so a script with several statements shows several plans.

## Read the Plan tab

The **Plan** tab lists each statement and its operators as indented rows. Indentation shows the tree: an operator's inputs sit one level below it.

### Row types

| Row | What it shows |
| --- | --- |
| **Plan** | `Plan 2 of 5 · actual`. Shown when there are several plans, or when a plan could not be shown or was cut. |
| Statement (bold) | The statement type and its text on one line, for example `SELECT · SELECT Name, City FROM dbo.Customers …`, with its estimated rows and subtree cost. |
| Note | A detail of the statement above it: an implicit conversion SQL Server reported, a **Missing index** suggestion, or **Parameters**. |
| Operator | One step of the plan, indented under the operator that consumes its rows. |

### Columns

| Column | Meaning |
| --- | --- |
| **Operator** | The physical operator, followed by the logical one in parentheses when they differ, for example `Hash Match (Inner Join)`. |
| **Object or index** | The table, the index after a dot and the alias after a space, for example `[dbo].[Orders].[PK_Orders] [o]`. |
| **Est. rows** | Estimated rows **for all executions**: the rows per execution multiplied by the estimated number of executions. This makes it comparable with the actual rows. |
| **Actual rows** | Only in actual plans: the rows the operator produced, added up over all threads and executions. |
| **Cost** | The operator's own share of its statement's estimated cost, in percent: its subtree cost minus the subtree costs of its inputs. |
| **Subtree** | The estimated subtree cost: this operator plus everything below it. |
| **Warnings** | The warnings found on the operator. |

All costs are SQL Server's estimates, also in an actual plan. When the pane is narrow, **Subtree** and then the **Warnings** text are hidden. Rows with warnings stay tinted and marked with a red **!**, and hovering over a row names its warnings in the status bar.

Scroll with the mouse wheel or the arrow keys. Click a row to select it: the selection decides which plan **Copy XML** and **Save .sqlplan** use.

### Parameters

For a parameterized statement, a **Parameters** note lists each parameter with the value SQL Server **compiled** the plan for and, in an actual plan, the **runtime** value, for example `@c compiled (7) · runtime (7)`. A difference between the two can explain a plan that suits one value but not another.

## Warnings

SQL Studio highlights five problems. Each one has a typical cause and fix.

| Warning | Where | What it means | What to try |
| --- | --- | --- | --- |
| **Implicit conversion** | Operator, or a note under the statement | A predicate compares values of different types, so SQL Server converts a column (`CONVERT_IMPLICIT`). That can prevent an index seek and distort estimates. | Compare with a value or variable of the column's exact type. |
| **Missing index** | Note under the statement | SQL Server's optimizer suggests an index that could help this statement, with its estimated impact. | Review it with **Insert in new tab**. It never runs by itself. |
| **Spill to tempdb** | Operator | A sort or hash ran out of its memory grant and wrote to `tempdb`. | Check the estimates feeding it, reduce the rows or columns it handles, or add a supporting index. |
| **No join predicate** | Join operator | Two inputs are joined without a condition, which multiplies rows. | Add the missing `ON` condition. |
| **Misestimate** | Operator, actual plans only | Estimated and actual rows differ by 10× or more (zero counts as one), shown as `Misestimate (est. 60000, actual 1850)`. | Update statistics, avoid hiding values from the optimizer, or recompile with the real value. |

Warning text is red. A row whose only warning is a misestimate is shown in gold.

### Missing index suggestions

A **Missing index** note shows the suggestion as a `CREATE INDEX` statement with every name in brackets. Its **Insert in new tab** button opens a new tab, such as `Index3.sql`, with text like:

```sql
-- Missing index suggested by SQL Server. Estimated impact: 87.5%
CREATE NONCLUSTERED INDEX [IX_Orders_OrderDate]
ON [PlanLab].[dbo].[Orders] ([OrderDate])
INCLUDE ([Total]);
```

SQL Studio never runs it. It is text for you to review: the suggestion considers one statement only, ignores the cost of maintaining the index on writes, and may overlap an index you already have. Rename it, adjust the columns, and run it yourself if it makes sense. On a **Production** connection, running it asks **Run on Production?** first.

## Copy XML and Save .sqlplan

The buttons at the right of the **Plan** tab act on the plan of the selected row:

| Button | What it does |
| --- | --- |
| **Explain** | Opens the AI chat with this plan attached. See [Explain a plan with the assistant](/performance/explain). |
| **Copy XML** (or **Ctrl+C**) | Copies the plan's showplan XML. |
| **Save .sqlplan** | Saves the XML as a `.sqlplan` file (the default name is `ExecutionPlan.sqlplan`). SQL Server Management Studio opens these files as graphical plans. |
| **Pin as baseline**, **Compare with baseline**, **×** | Keep this plan in memory, compare a later plan with it side by side, and clear it. Nothing runs. See [Compare plans](/performance/compare-plans). |

SQL Studio reads plan XML with a parser that refuses DTDs and external entities. It keeps up to 256 plans per run, 8 MiB per plan and 32 MiB in all. A larger plan shows a **Plan** row with **plan too large to show (over 8 MiB, or 32 MiB in all)** and has no XML to copy. A plan with more than 2,000 statements or 20,000 operators shows **only the first statements and operators**.

## Examples, from simple to complex

Run each example on the practice database. Your plans can differ in details, depending on your server version, settings and statistics.

### 1. A single-row seek

```sql
SELECT Name, City
FROM dbo.Customers
WHERE CustomerId = 42;
```

Press **Ctrl+L**. The plan has one operator: `Clustered Index Seek` on `[dbo].[Customers].[PK_Customers]`, with an estimate of 1 row. This is the cheapest way to read one row. SQL Server may parameterize such a simple query, in which case a **Parameters** note shows the value it compiled for.

### 2. A scan that suggests an index

```sql
SELECT OrderId, Total
FROM dbo.Orders
WHERE OrderDate >= '2026-11-01';
```

No index starts with `OrderDate`, so SQL Server reads the whole table with a `Clustered Index Scan` and usually adds a **Missing index** note for an index on `OrderDate` that includes `Total`. Keep this suggestion in mind for example 4.

### 3. An implicit conversion

`Code` is `varchar`, but this query compares it with an `nvarchar` literal (the `N` prefix):

```sql
SELECT CustomerId, Name
FROM dbo.Customers
WHERE Code = N'C-00042';
```

The operator that reads `Customers` shows **Implicit conversion**, because SQL Server converts every `Code` value to `nvarchar` before comparing. Remove the `N` so both sides have the same type:

```sql
SELECT CustomerId, Name
FROM dbo.Customers
WHERE Code = 'C-00042';
```

The warning disappears. With an index on `Code`, the corrected query can seek instead of scanning:

```sql
CREATE INDEX IX_Customers_Code ON dbo.Customers (Code);
```

### 4. A join with a missing index

```sql
SELECT c.City, COUNT_BIG(*) AS Orders, SUM(o.Total) AS Revenue
FROM dbo.Orders AS o
JOIN dbo.Customers AS c ON c.CustomerId = o.CustomerId
WHERE o.OrderDate >= '2026-11-01'
GROUP BY c.City
ORDER BY Revenue DESC;
```

The estimated plan typically shows a join (for example `Hash Match (Inner Join)`), an aggregate, a sort, and a scan of `[dbo].[Orders]` with alias `[o]` that carries most of the **Cost**. A **Missing index** note proposes an index on `OrderDate` that includes `CustomerId` and `Total`.

1. Click **Insert in new tab** on the note.
2. Read the suggestion and give it a name you like.
3. Run it with **F5** in that tab.
4. Go back to the query and press **Ctrl+L** again. The scan of `Orders` becomes an `Index Seek` on the new index, and the statement's subtree cost drops.

To measure the difference instead of reading estimates, see [I/O and time statistics](/performance/statistics).

### 5. Estimated versus actual rows

A local variable hides its value from the optimizer, which then guesses:

```sql
DECLARE @since date = '2026-11-25';

SELECT OrderId, Total
FROM dbo.Orders
WHERE OrderDate >= @since;
```

1. Press **Ctrl+M** to include the actual plan, then **F5**.
2. In the **Plan** tab, compare **Est. rows** and **Actual rows** on the operator that reads `Orders`. The guess is typically far from the real count, and SQL Studio marks the operator with **Misestimate**.
3. Add `OPTION (RECOMPILE)`, which lets SQL Server compile with the variable's current value, and run again:

   ```sql
   DECLARE @since date = '2026-11-25';

   SELECT OrderId, Total
   FROM dbo.Orders
   WHERE OrderDate >= @since
   OPTION (RECOMPILE);
   ```

The estimate now follows the value, and the warning goes away.

### 6. Parameters in an actual plan

```sql
EXEC sys.sp_executesql
    N'SELECT OrderId, Total FROM dbo.Orders WHERE CustomerId = @c',
    N'@c int',
    @c = 7;
```

With **Include actual plan** on, the statement shows a **Parameters** note with the compiled and runtime values of `@c`. If you later run it with another value while the cached plan is reused, the two values can differ.

### 7. A join without a predicate

Old-style comma joins make it easy to forget a condition:

```sql
SELECT COUNT_BIG(*)
FROM dbo.Customers AS c, dbo.Orders AS o
WHERE o.OrderDate = '2026-11-30';
```

Look at it with **Ctrl+L** only. The join between `c` and `o` has no condition, and SQL Server typically flags it with **No join predicate**. Every customer is paired with every matching order. The fix is the missing condition:

```sql
SELECT COUNT_BIG(*)
FROM dbo.Customers AS c
JOIN dbo.Orders AS o ON o.CustomerId = c.CustomerId
WHERE o.OrderDate = '2026-11-30';
```

## Troubleshooting

| Message or problem | What it means |
| --- | --- |
| **Estimated plan refused · line N** | The script changes a plan option. Remove that statement; SQL Studio manages `SHOWPLAN_XML` itself. |
| **Syntax error · line N** | A batch does not parse. Use **Go to line** to fix it. |
| **Invalid GO on line N** | A `GO` line has something other than a positive count after it. |
| `SHOWPLAN permission denied` | Ask for the `SHOWPLAN` permission in the database. |
| `Invalid object name` under **Ctrl+L** | The script refers to an object it would create. See the note in [When SQL Studio refuses a script](#when-sql-studio-refuses-a-script). |
| The **Plan** tab is empty after a run | **Include actual plan** was off for this tab. Press **Ctrl+M** and run again. |
| **plan too large to show** | The plan is over 8 MiB, or the run's plans are over 32 MiB together. Examine fewer statements at a time. |
| **the plan XML could not be read** | The server returned XML SQL Studio could not parse. |
| **This plan has no XML to copy** | The selected plan was too large, so its XML was not kept. |
| The session closed after a plan | SQL Studio could not turn `SHOWPLAN_XML` or `STATISTICS XML` off and closed the session on purpose. Reconnect. |

## Next steps

- Check whether a change helped with [Compare plans](/performance/compare-plans).
- Measure reads and CPU time with [I/O and time statistics](/performance/statistics).
- [Explain a plan with the assistant](/performance/explain).
- Follow the [Tune a slow query](/tutorials/tune-query) tutorial.
