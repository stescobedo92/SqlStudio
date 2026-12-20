---
title: Compare plans
description: Pin an execution plan as a baseline, produce another plan after a change, and compare both side by side, operator by operator, with deltas in rows and cost, added or removed warnings, and the run's time and reads.
---

# Compare plans

When you tune a query, the question is always the same: did the change help? **Compare plans** answers it in the **Plan** tab. Pin the plan you have as a **baseline**, change the query, an index or a setting, produce another plan, and compare both side by side.

**What you'll learn**

- How to pin a baseline, compare a later plan with it and clear it.
- How SQL Studio aligns the two plans and what each column and mark means.
- How to include elapsed time and logical reads in the comparison.

**Prerequisites**

- A connection to SQL Server or Azure SQL Database, with plans as described in [Execution plans](/performance/plans). The SQLite sample has no plans.

::: info Comparing runs nothing
Pinning, comparing and clearing work on plans already in memory. They never send anything to the server, and the baseline is never saved: it lasts until you clear it or close SQL Studio.
:::

## Compare two plans

1. Produce the first plan: **Ctrl+L** for an estimated plan, or turn on **Query → Include actual plan** (**Ctrl+M**) and run the query.
2. In the **Plan** tab, choose **Pin as baseline**. The status bar confirms which kind of plan you pinned.
3. Change something: rewrite the query, add an index, update statistics, or open another tab with a variant of the query.
4. Produce the new plan the same way.
5. Choose **Compare with baseline**. The **Plan** tab shows both plans side by side.
6. Choose **Back to plan** to return to the current plan. The baseline stays pinned until you choose **×** (**Clear baseline**).

![The Plan tab after pinning a baseline, with Pin as baseline and Compare with baseline in its toolbar](/screenshots/en/plan-baseline.png)

There is one baseline at a time, shared by every tab, so you can pin a plan in one tab and compare a plan from another. **Pin as baseline** again replaces it.

Compare plans of the same kind for the clearest result: an actual plan with an actual plan, an estimated plan with an estimated plan.

## Read the comparison

![Compare with baseline: the summary of costs, time and reads, then both plans aligned row by row](/screenshots/en/plan-compare.png)

### The summary

The two lines above the rows sum up the change:

| Item | What it shows |
| --- | --- |
| **Estimated cost** | The estimated cost of every statement, before → after, and the change in percent. |
| **Elapsed** | The elapsed time SQL Server reported, summed over the statements. Shown when the runs had **I/O and time statistics** on. |
| **Logical reads** | The logical reads SQL Server reported, summed over the tables. Shown when the runs had **I/O and time statistics** on. |
| **Baseline** and **Current** | The kind of each plan, and the tab the baseline came from. |

A green percentage is an improvement, a red one a regression.

### Rows

Statements are compared in order: the first statement of the baseline with the first of the current plan, and so on. A statement that only one side has is added or removed.

Within each statement, SQL Studio aligns the operator trees:

- An operator with the same physical and logical operator, object and index, in the same place, lines up with its counterpart.
- An inserted operator, such as a new **Sort** above a scan, appears as added, and the scan below it stays aligned.
- Operators left over at the same place in the tree are paired and marked as changed, for example a **Clustered Index Scan** that became an **Index Seek**.
- Anything only one side has, with everything below it, is added or removed.

| Mark | Meaning |
| --- | --- |
| (none) | The same operator in both plans. Its numbers can still differ. |
| **~** | Changed: another operator, object or index at the same place, or a statement whose text changed. |
| **+** | Added: only in the current plan. Its name is green. |
| **−** | Removed: only in the baseline. Its name is red. |

### Columns

| Column | Meaning |
| --- | --- |
| **Baseline** / **Current** | The operator on each side, indented as in its tree. |
| **Est. rows** | Estimated rows for all executions, before → after. |
| **Actual rows** | Rows the operator produced, in actual plans. |
| **Cost** | The operator's own share of its statement's estimated cost, before → after. Hidden when the pane is narrow. |
| **Subtree** | The estimated subtree cost, before → after, and the change in percent, green when it fell and red when it rose. |
| **Warnings** | Warnings that appeared (**+**, red) or went away (**−**, green): implicit conversion, missing index, spill to tempdb, no join predicate and misestimate. |

A number that did not change is shown once. Hover over a row to read every value with its exact difference and percentage in the status bar.

## Include time and reads

Costs are estimates. To compare what the server actually did, turn on **Query → I/O and time statistics** for both runs. SQL Studio sums the *elapsed time* of each *SQL Server Execution Times* report and the *logical reads* of each *Table* report from **Messages**, and shows them in the summary. See [I/O and time statistics](/performance/statistics).

## Example: fix an implicit conversion and a misestimate

This example uses the practice database from [Execution plans](/performance/plans#a-practice-database).

1. Open a tab, turn on **Include actual plan** (**Ctrl+M**) and **I/O and time statistics**, then run:

   ```sql
   DECLARE @since date = '2026-11-25', @code nvarchar(20) = N'C-00042';

   SELECT o.OrderId, o.Total
   FROM dbo.Orders AS o
   JOIN dbo.Customers AS c ON c.CustomerId = o.CustomerId
   WHERE o.OrderDate >= @since AND c.Code = @code;
   ```

2. In the **Plan** tab, choose **Pin as baseline**.
3. Fix the two problems: give `@code` the column's type, `varchar(20)`, and let SQL Server compile with the variables' values:

   ```sql
   DECLARE @since date = '2026-11-25', @code varchar(20) = 'C-00042';

   SELECT o.OrderId, o.Total
   FROM dbo.Orders AS o
   JOIN dbo.Customers AS c ON c.CustomerId = o.CustomerId
   WHERE o.OrderDate >= @since AND c.Code = @code
   OPTION (RECOMPILE);
   ```

4. Run it, then choose **Compare with baseline**. The operator that read `Customers` loses **Implicit conversion**, the estimates move closer to the actual rows, and the summary shows the change in cost, time and reads.

Your plans can differ from these, depending on your server version, settings and statistics.

## Troubleshooting

| What you see | What it means |
| --- | --- |
| No **Compare with baseline** button | No baseline is pinned yet. Choose **Pin as baseline** first. |
| No **Pin as baseline** button | The **Plan** tab has no plan. Produce one with **Ctrl+L**, or with **Ctrl+M** and a run. |
| The toolbar shows fewer buttons | The window is too narrow for the whole toolbar. **Query → Pin plan as baseline**, **Compare plan with baseline** and **Clear plan baseline** do the same, also from the command palette (**Ctrl+Shift+P**). |
| **Elapsed** and **Logical reads** are missing | The runs had **I/O and time statistics** off. Turn it on and run again. |
| Most rows are **+** and **−** | The plans differ too much to align operator by operator, for example the plans of two different queries. |

## Next steps

- [Execution plans](/performance/plans)
- [I/O and time statistics](/performance/statistics)
- [Tune a slow query](/tutorials/tune-query)
