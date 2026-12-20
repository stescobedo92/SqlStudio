---
title: Tune a slow query
description: An advanced tutorial. Build a deliberately slow query with an implicit conversion and no index, read its estimated and actual plans, measure I/O, create the missing index SQL Server suggests, fix a misestimate and ask the assistant to explain the plan.
---

# Tune a slow query

<Badge type="danger" text="Advanced" /> · 40 minutes

You load 200,000 rows into a table with no useful index, write a query that hides an implicit conversion, and then tune it the way you would on a real server: read the estimated plan, turn on the actual plan and I/O statistics, spot the warnings, take SQL Server's missing index suggestion into a new tab, review it, create it and measure again. At the end you ask the AI assistant to explain a plan and check exactly what it receives.

| | |
| --- | --- |
| **You need** | The LocalDB connection and the `SqlStudioPractice` database from [Connect to LocalDB](/tutorials/localdb). For the last step, an AI provider set up as in [Run an Agent task](/tutorials/agent-task). |
| **You will have** | A query that went from a full scan of about 1,240 pages to an index seek of a few pages, and a method you can repeat on any query. |
| **Engine** | SQL Server. The SQLite sample has no execution plans. |

::: info Your numbers will differ slightly
The row counts in this tutorial are exact, because the data is generated deterministically. Costs, estimates and page counts depend on the SQL Server version and its statistics. The figures here come from SQL Server 2025 LocalDB and are meant as orders of magnitude.
:::

## Background: three tools in SQL Studio

| Tool | How | What runs | Where it shows |
| --- | --- | --- | --- |
| Estimated plan | **Query → Display estimated plan** or **Ctrl+L** | Nothing. SQL Server compiles each batch under `SET SHOWPLAN_XML` and returns the plan without executing it. | **Plan** tab |
| Actual plan | **Query → Include actual plan** or **Ctrl+M**, then **F5** | The script, normally, wrapped in `SET STATISTICS XML ON` / `OFF` | **Plan** tab, with actual row counts |
| I/O and time statistics | **Query → I/O and time statistics**, then **F5** | The script, wrapped in `SET STATISTICS IO, TIME ON` / `OFF` | **Messages** |

**Include actual plan** and **I/O and time statistics** belong to the tab: their menu items show a check mark while on, and the status bar confirms each change, for example **Actual plan on: runs in this tab also return their plans**.

## Step 1: Create the test table

Choose `SqlStudioPractice` in the database selector, open a new tab and run this script. It creates `dbo.TuneOrders` with a clustered primary key and nothing else, then inserts 200,000 rows. `CustomerCode` is stored as `varchar`, which is the root of the first problem.

```sql
CREATE TABLE dbo.TuneOrders (
    OrderId      int IDENTITY(1,1) NOT NULL CONSTRAINT PK_TuneOrders PRIMARY KEY,
    CustomerCode varchar(20)   NOT NULL,
    CustomerId   int           NOT NULL,
    Status       varchar(20)   NOT NULL,
    OrderDate    date          NOT NULL,
    Total        decimal(10,2) NOT NULL
);
GO

WITH numbers AS (
    SELECT TOP (200000) ROW_NUMBER() OVER (ORDER BY (SELECT NULL)) AS i
    FROM sys.all_objects AS a
    CROSS JOIN sys.all_objects AS b
)
INSERT INTO dbo.TuneOrders (CustomerCode, CustomerId, Status, OrderDate, Total)
SELECT 'C' + RIGHT('0000' + CAST(i % 5000 AS varchar(10)), 5),
       i % 5000,
       CASE WHEN i % 100 = 0 THEN 'Pending' ELSE 'Delivered' END,
       DATEADD(day, -CAST(i % 730 AS int), CAST('20261218' AS date)),
       CAST((i % 997) * 1.25 AS decimal(10,2))
FROM numbers;
```

**You should see** **Query completed · 200000 rows affected**. Each of the 5,000 customer codes (`C00000` to `C04999`) has 40 orders, and exactly 2,000 orders (1%) are `Pending`.

::: tip Why it runs in under a minute
The cross join of `sys.all_objects` with itself only produces row numbers; the script reads it and writes nothing to system objects. Every editor command has a 60-second timeout, and this insert takes about a second on LocalDB.
:::

## Step 2: Write the slow query

```sql
SELECT OrderId, OrderDate, Total
FROM dbo.TuneOrders
WHERE CustomerCode = N'C00042'
ORDER BY OrderDate;
```

The `N` prefix makes `N'C00042'` an `nvarchar` literal. The column is `varchar`, so SQL Server has to convert one side to compare them, and data type precedence makes it convert the **column**. That is easy to miss in code review, and it is exactly what an ORM or a parameter declared as `nvarchar` produces.

## Step 3: Read the estimated plan

Press **Ctrl+L**. **You should see** **Estimated plan ready · nothing was executed** in the status bar and the **Plan** tab open beside **Messages**.

![The Plan tab with an estimated plan as indented operator rows, one highlighted with an Implicit conversion warning](/screenshots/en/plan-estimated.png)

The view is a tree of indented rows:

| Row | Content |
| --- | --- |
| Statement | `SELECT · SELECT OrderId, OrderDate, Total FROM dbo.TuneOrders WHERE …`, its estimated rows and estimated subtree cost |
| `Sort` | Orders the rows by `OrderDate` |
| `Clustered Index Scan` | Reads `[dbo].[TuneOrders].[PK_TuneOrders]` from start to end, highlighted, with **!** and **Implicit conversion** in **Warnings** |

The columns are **Operator**, **Object or index**, **Est. rows** (for all executions), **Cost** (the operator's own share of the statement's estimated cost), **Subtree** (estimated subtree cost) and **Warnings**. Hover over a highlighted row: the status bar names its warnings even when the pane is too narrow to show them.

SQL Studio marks a row with **Implicit conversion** when one of its predicates contains `CONVERT_IMPLICIT`. Here, every one of the 200,000 values of `CustomerCode` is converted to `nvarchar` before the comparison.

::: info Nothing ran
In plan mode, SQL Server compiles each statement and returns its plan without executing it. That is why an estimated plan needs no Production confirmation and is not recorded in the query history. SQL Studio parses every batch first and refuses a script that would turn plan mode off by itself, such as one containing `SET SHOWPLAN_XML OFF`.
:::

## Step 4: Remove the conversion

Write the literal with the column's type:

```sql
SELECT OrderId, OrderDate, Total
FROM dbo.TuneOrders
WHERE CustomerCode = 'C00042'
ORDER BY OrderDate;
```

Press **Ctrl+L** again. **You should see** the same two operators, without the **Implicit conversion** warning, and a new highlighted note under the statement:

```text
Missing index · impact 98.7539%: CREATE NONCLUSTERED INDEX [IX_TuneOrders_CustomerCode] ON [SqlStudioPractice].[dbo].[TuneOrders] ([CustomerCode]);
```

with an **Insert in new tab** button at the end of the row. The exact impact varies slightly from run to run. Now that the predicate is sargable, the optimizer can tell how much an index on `CustomerCode` would help: it estimates that the query would cost about 99% less.

## Step 5: Measure the actual plan and I/O

1. Press **Ctrl+M**. The status bar says **Actual plan on: runs in this tab also return their plans**, and **Query → Include actual plan** shows a check mark.
2. Choose **Query → I/O and time statistics**. The status bar says **I/O and time statistics on: they appear in Messages**.
3. Press **F5**.

**You should see** 40 rows in **Results**. Open the **Plan** tab: it now has an **Actual rows** column. The scan returned `40` actual rows against an estimate close to 40.

![The actual plan with Est. rows and Actual rows side by side](/screenshots/en/plan-actual.png)

Open **Messages**. Among the parse and compile times, find the I/O report:

```text
Table 'TuneOrders'. Scan count 1, logical reads 1243, physical reads 0, …
 SQL Server Execution Times:
   CPU time = 15 ms,  elapsed time = 8 ms.
```

`logical reads 1243` means SQL Server read about 1,243 pages of 8 KB from memory to return 40 rows: the whole table.

::: info An actual-plan run is an ordinary run
With **Include actual plan** on, **F5** executes the script for real. It waits for the Production confirmation when one applies, is recorded in the query history and reads `@@TRANCOUNT` afterwards. The plans move out of the result sets into the **Plan** tab.
:::

## Step 6: Insert the suggested index and review it

In the **Plan** tab, click **Insert in new tab** on the missing index row. A tab named like **Index7.sql** opens with:

```sql
-- Missing index suggested by SQL Server. Estimated impact: 98.7539%
CREATE NONCLUSTERED INDEX [IX_TuneOrders_CustomerCode]
ON [SqlStudioPractice].[dbo].[TuneOrders] ([CustomerCode]);
```

SQL Studio never runs a suggestion: it only opens it as text, with every name in brackets so no name can end the statement early. Review it like any change you did not write:

- **Is the key right?** `CustomerCode` is the column in the `WHERE` clause. Yes.
- **Does it cover the query?** The query also returns `OrderDate` and `Total`. Without them in the index, SQL Server has to look up each row in the clustered index. With only 40 rows that is cheap, but adding them as included columns makes the index cover the query completely.
- **What does it cost?** Every insert and update of those columns now maintains one more index. On a practice table, that is fine.

Edit the statement to include the two columns:

```sql
CREATE NONCLUSTERED INDEX [IX_TuneOrders_CustomerCode]
ON [SqlStudioPractice].[dbo].[TuneOrders] ([CustomerCode])
INCLUDE ([OrderDate], [Total]);
```

Press **F5** to create it. **You should see** **Query completed · 0 rows affected**.

::: warning Treat suggestions as hints
Missing index suggestions come from the optimizer's view of a single query. They ignore other queries, existing indexes with a similar key and the cost of maintaining the index. Check them against the whole workload before creating them on a shared server.
:::

## Step 7: Measure again

Go back to the query tab (actual plan and statistics are still on) and run the query of step 4 again.

**You should see**:

- in **Plan**, an `Index Seek` on `[dbo].[TuneOrders].[IX_TuneOrders_CustomerCode]` under the `Sort`, with no missing index note;
- in **Messages**, `Table 'TuneOrders'. Scan count 1, logical reads 3`, or a similarly small number.

From about 1,240 pages to 3. Now run the original query with `N'C00042'` once more:

**You should see** an `Index Scan` of the new index, still flagged **Implicit conversion**, a statement note such as `Seek Plan: CONVERT_IMPLICIT(nvarchar(20),[SqlStudioPractice].[dbo].[TuneOrders].[CustomerCode],0)=[@1]`, and around 795 logical reads. The index exists, but the conversion prevents a seek. Fixing the data type mattered as much as the index.

## Step 8: Spot a misestimate

Statistics drive the optimizer's estimates. A local variable hides its value from the optimizer at compile time. Run this with the actual plan still on:

```sql
DECLARE @status varchar(20) = 'Pending';

SELECT OrderId, OrderDate, Total
FROM dbo.TuneOrders
WHERE Status = @status;
```

**You should see** 1,000 rows in **Results** with **(limit)** in the status bar: the query returned 2,000 rows and the grid keeps the first 1,000 per result set. In **Plan**, the `Clustered Index Scan` row is highlighted with:

```text
Misestimate (est. 100000, actual 2000)
```

SQL Studio flags an estimate that differs from the actual row count by a factor of 10 or more. A note row under the statement also shows `Parameters: @status runtime 'Pending'`: in an actual plan, SQL Server reports the runtime value of the variable. Without the value, SQL Server assumed that each of the two distinct statuses covers half of the table. On a bigger query, an estimate 50 times too high can choose the wrong join type or grant far too much memory.

One way to fix it is to let SQL Server see the value when it compiles:

```sql
DECLARE @status varchar(20) = 'Pending';

SELECT OrderId, OrderDate, Total
FROM dbo.TuneOrders
WHERE Status = @status
OPTION (RECOMPILE);
```

**You should see** an estimate close to 2,000 and no misestimate warning. With a realistic estimate, SQL Server may now also suggest an index on `Status`.

## Step 9: Save or copy the plan

Click a row of a plan to select it, then:

| Button | Result |
| --- | --- |
| **Copy XML** or **Ctrl+C** | The raw showplan XML of the selected plan on the clipboard |
| **Save .sqlplan** | A save dialog for `ExecutionPlan.sqlplan`, which SQL Server Management Studio opens graphically |

## Step 10: Explain the plan with the assistant

This step needs an AI provider. See [Set up the assistant](/ai/) or the first steps of [Run an Agent task](/tutorials/agent-task).

1. With the misestimate plan from step 8 in the **Plan** tab, click **Explain**.
2. The AI chat panel opens with **Explain this execution plan and suggest improvements** in the message box and an attachment line, **Execution plan · *tab* · *size* KiB**. Under it: **Actual counts and parameters go only if you share results.**

![The AI chat with the plan attached and the Explain question ready to send](/screenshots/en/plan-explain.png)

3. Nothing has been sent yet. Edit the question if you want, or click the attachment line to remove the plan.
4. Click **Send**. On a connected database, the task approval **Allow this task?** opens. Select **Ask · inspect schema** and click **Use schema**.

**You should see** the answer appear in the chat. Any SQL it suggests is a code block with **Run**, which goes through its own review before anything executes.

::: details What the provider receives with the plan
SQL Studio sends a **text summary** of the plan, never the XML. The summary is capped at 16 KiB and marked when it is cut. It contains:

- the statement text,
- the operators with their object and index names,
- estimated rows and costs,
- warnings such as implicit conversions and spills,
- missing index suggestions.

Actual row counts and parameter values, both the compiled and the runtime values, stay out. They are added only if you choose **Agent · allow read-only queries** and select **Share 5 rows × 6 columns per result, plan row counts and parameters** in the approval. The provider also receives your question, the recent conversation and the SQL dialect. See [Control access to your data](/ai/privacy).
:::

## Clean up

Turn off **Include actual plan** (**Ctrl+M**) and **I/O and time statistics** in the tab, then drop the table:

```sql
DROP TABLE IF EXISTS dbo.TuneOrders;
```

Dropping the table also drops its index.

## Common mistakes

| Symptom | Cause and fix |
| --- | --- |
| The **Plan** tab says execution plans need SQL Server | The tab belongs to the SQLite sample. Use a SQL Server connection. |
| **Estimated plan refused · line N** | The script changes `SHOWPLAN_XML`, `SHOWPLAN_ALL`, `SHOWPLAN_TEXT`, `STATISTICS XML`, `STATISTICS PROFILE`, `NOEXEC`, `PARSEONLY` or `FMTONLY`. Remove that statement: SQL Studio sets plan mode itself. |
| The estimated plan of a later statement fails with `Invalid object name` | The script creates the table in an earlier statement. Under plan mode nothing runs, so the table does not exist yet. Create it first, then ask for the plan. |
| No **Actual rows** column | **Include actual plan** is off for this tab. Press **Ctrl+M** and run again. |
| No I/O lines in **Messages** | **Query → I/O and time statistics** is off for this tab. |
| No missing index note | SQL Server only suggests indexes for plans it fully optimizes. Very simple queries can get a trivial plan without suggestions. |
| **plan too large to show** | A single plan is over 8 MiB, or the plans of one run exceed 32 MiB in total. Ask for the plan of a smaller part of the script. |

## Next steps

- [Execution plans](/performance/plans) documents every column, warning and limit of the **Plan** tab.
- [I/O and time statistics](/performance/statistics) explains the **Messages** output.
- [Explain a plan](/performance/explain) covers the assistant flow in detail.
