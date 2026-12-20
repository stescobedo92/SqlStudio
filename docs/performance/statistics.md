---
title: I/O and time statistics
description: Turn on SET STATISTICS IO and TIME for a tab's runs, read the reports in Messages, and compare a query before and after adding an index.
---

# I/O and time statistics

Execution plans tell you what SQL Server *plans* to do. I/O and time statistics tell you what a run *cost*: how many pages each table read and how much CPU and elapsed time each statement took. They are the simplest way to check whether a change, such as a new index, really helped.

**Prerequisites**

- A connection to SQL Server or Azure SQL Database. The SQLite sample has no statistics: there, the toggle stays off and the status bar shows *I/O and time statistics need SQL Server.*
- Permission to run the statements. Per Microsoft's documentation, these options need no `SHOWPLAN` permission.

## Turn statistics on

1. Open the tab whose runs you want to measure.
2. Choose **Query → I/O and time statistics**. The menu item shows a check mark, and the status bar says **I/O and time statistics on: they appear in Messages**.
3. Run the query with **F5**, **Ctrl+Enter** or **Execute**.
4. Open the **Messages** tab beside **Results** to read the reports.

Choose the menu item again to turn it off (**I/O and time statistics off**). Like **Include actual plan**, the setting belongs to the tab: other tabs keep their own.

![Messages with the STATISTICS IO and TIME reports of a run](/screenshots/en/messages.png)

### What SQL Studio does

Around each run of the tab, SQL Studio sends `SET STATISTICS IO, TIME ON;` before your batches and `SET STATISTICS IO, TIME OFF;` after them, each in its own command. Your script is not changed, and the history records it exactly as you wrote it. The `OFF` statement is sent also after an error or a cancellation. If it fails, SQL Studio closes the session instead of leaving the options on, and you reconnect.

A run with statistics is an ordinary run: it executes your script, waits for the **Run on Production** confirmation when one applies and is recorded in the [query history](/run/history). You can combine it with **Include actual plan** (**Ctrl+M**) to get both the plan and the statistics of the same run.

## Read the reports

SQL Server returns the reports as informational messages. **Messages** shows them in order, mixed with any other messages of the run, such as `PRINT` output.

### STATISTICS TIME

```text
SQL Server parse and compile time:
   CPU time = n ms, elapsed time = n ms.

 SQL Server Execution Times:
   CPU time = n ms,  elapsed time = n ms.
```

| Line | Meaning |
| --- | --- |
| Parse and compile time | Time spent building the plan. It is often 0 when SQL Server reuses a cached plan. |
| Execution Times, **CPU time** | Processor time the statement used. |
| Execution Times, **elapsed time** | Wall-clock time, including waits for disk, locks and sending rows to SQL Studio. |

When elapsed time is much larger than CPU time, the statement spent most of its time waiting.

### STATISTICS IO

One line per table the statement touched:

```text
Table 'Orders'. Scan count n, logical reads n, physical reads n, page server reads n,
read-ahead reads n, page server read-ahead reads n, lob logical reads n, lob physical reads n,
lob page server reads n, lob read-ahead reads n, lob page server read-ahead reads n.
```

| Counter | Meaning |
| --- | --- |
| **Scan count** | How many seeks or scans started on the table. |
| **logical reads** | 8-KB pages read from memory. The most useful number to compare: it does not depend on what happened to be cached. |
| **physical reads**, **read-ahead reads** | Pages that had to come from disk first. They drop when you run the same query again and the pages are cached. |
| **lob …** | The same counters for large values such as `nvarchar(max)` and `varbinary(max)`. |
| **page server …** | Reads from page servers in Azure SQL Database Hyperscale. Zero elsewhere. |

A `Table 'Worktable'` or `Table 'Workfile'` line comes from temporary structures SQL Server built in `tempdb` for a sort, hash or spool.

::: tip Compare logical reads, not milliseconds
Timing varies with the load on the server and with the cache. Logical reads stay the same for the same plan and data, so they show the effect of a change clearly. Run each version twice and compare the second run.
:::

## Compare before and after an index

These steps use the practice tables from [Execution plans](/performance/plans#a-practice-database).

### 1. Measure a seek

```sql
SELECT Name, City
FROM dbo.Customers
WHERE CustomerId = 42;
```

With statistics on, **Messages** shows one `Table 'Customers'` line with a scan count of 1 and only a few logical reads: a seek touches a handful of pages.

### 2. Measure a scan

```sql
SELECT OrderId, Total
FROM dbo.Orders
WHERE OrderDate >= '2026-11-01';
```

Run it twice. Note the **logical reads** on the `Table 'Orders'` line of the second run. Because no index starts with `OrderDate`, SQL Server reads every page of the table.

### 3. Add an index and measure again

```sql
CREATE NONCLUSTERED INDEX IX_Orders_OrderDate
ON dbo.Orders (OrderDate)
INCLUDE (Total);
```

Run the query from step 2 again, twice. The logical reads on `Table 'Orders'` drop to a fraction of the earlier number, because SQL Server now seeks to the first matching date and reads only the matching rows. Press **Ctrl+L** to confirm that the plan uses `IX_Orders_OrderDate`.

### 4. Measure a join

```sql
SELECT c.City, COUNT_BIG(*) AS Orders, SUM(o.Total) AS Revenue
FROM dbo.Orders AS o
JOIN dbo.Customers AS c ON c.CustomerId = o.CustomerId
WHERE o.OrderDate >= '2026-11-01'
GROUP BY c.City
ORDER BY Revenue DESC;
```

**Messages** now lists a line for each table, and possibly a `Worktable` line for the aggregation or sort. Add up the logical reads to compare versions of the query.

### 5. Combine with the actual plan

Turn on **Include actual plan** (**Ctrl+M**) as well and run the join again. The **Plan** tab shows which operator read which table, and **Messages** shows what each table cost. Together they tell you where to look first.

### Clean up

To get back to the starting point, drop the index:

```sql
DROP INDEX IX_Orders_OrderDate ON dbo.Orders;
```

::: warning Shared servers
Do not clear the server's caches to get "cold" numbers on a server other people use. Compare logical reads instead.
:::

## Troubleshooting

| Problem | What to check |
| --- | --- |
| **Messages** has no statistics | The toggle is per tab. Check **Query → I/O and time statistics** in the tab you ran. |
| The menu item does nothing and the status bar says *I/O and time statistics need SQL Server.* | You are on the SQLite sample. Statistics, like plans, need SQL Server. |
| There are more lines than you expected | Every statement reports, including those in procedures you call. |
| The session closed after a run | SQL Studio could not turn the options off and closed the session on purpose. Reconnect. |
| Times change a lot between runs | Normal. Compare logical reads and run each version more than once. |

## Next steps

- Read the [execution plan](/performance/plans) of a slow statement.
- [Explain a plan with the assistant](/performance/explain).
- Follow the [Tune a slow query](/tutorials/tune-query) tutorial.
