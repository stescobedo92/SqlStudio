---
title: Build a report on the sample
description: A beginner tutorial on the built-in SQLite sample. Explore the tables, build a revenue-by-city report from SELECT to JOIN, then sort, filter, total and export the results.
---

# Build a report on the sample

<Badge type="tip" text="Beginner" /> · 20 minutes

In this tutorial you build a small sales report, one clause at a time, on the database that ships with SQL Studio. Then you use the result grid to sort, filter, total a range of cells and export the report.

| | |
| --- | --- |
| **You need** | SQL Studio installed. No server, account or network connection. |
| **You will have** | A revenue-by-city report written two ways (from a view and from the base tables), saved as a `.sql` file, plus a CSV and a JSON copy of its result. |
| **Engine** | SQLite, through the **Local sample (SQLite)** connection. |

::: info About the sample
**Local sample (SQLite)** creates an in-memory database with 60 fictional sales every time it connects. Closing the sample session discards every change, so you can experiment freely. If you deleted the sample connection, choose **Connection → Open local sample** to bring it back.
:::

## The sample database

The sample has three tables and one view. All objects live in the `main` schema.

| Object | Kind | Columns |
| --- | --- | --- |
| `Customers` | Table, 10 rows | `Id` (primary key), `Name`, `City` |
| `Products` | Table, 5 rows | `Id` (primary key), `Product`, `Price` |
| `Orders` | Table, 60 rows | `Id` (primary key), `CustomerId` → `Customers.Id`, `ProductId` → `Products.Id`, `Quantity`, `OrderDate`, `Status` |
| `Sales` | View | `OrderID`, `Customer`, `City`, `Product`, `OrderDate`, `Status`, `Total` |

`Sales` joins the three tables for you. `Total` is `ROUND(Quantity * Price, 2)`. Each order has one of three statuses: `Delivered` (30 orders), `Shipped` (15) or `Pending` (15).

## Step 1: Open the sample

1. Start SQL Studio. On a first launch, Object Explorer on the left lists **Local sample (SQLite)**, and SQL Studio connects to it in the background.
2. When the sample connects, the **Sales.sql** tab runs its starter query on its own. This happens only for the sample: on a real server, the first query waits for you to press **F5**.

![SQL Studio showing the Local sample connection, the Sales.sql tab and 60 rows in the result grid](/screenshots/en/sample-query.png)

**You should see** a grid with the columns `OrderID`, `Customer`, `City`, `Product`, `OrderDate`, `Status` and `Total`, and **60 rows** at the right end of the status bar. The newest order, `1084`, is on top.

::: tip Check the active connection
The status bar and the toolbar always name the connection and database a tab runs on. For the sample, the toolbar shows **Local sample · SQLite** and the database selector shows `main`.
:::

## Step 2: Explore the tables

1. In Object Explorer, expand **Local sample (SQLite)**, then **Databases**, then `main`. You see **Tables (3)** and **Views (1)**.
2. Expand **Tables (3)** and click `main.Customers`. SQL Studio opens a **Customers.sql** tab with a generated preview and runs it:

   ```sql
   SELECT *
   FROM "main"."Customers"
   LIMIT 100;
   ```

   **You should see** 10 customers, from *Ana Torres* in Monterrey to *Raúl Flores* in Tijuana.

3. Click the arrow beside `main.Orders` instead of its name. The tree lists its columns with their types and marks the primary key. Nothing runs.
4. Right-click `main.Products` and choose **Properties** to open a read-only metadata query, or **Script Table as → SELECT LIMIT 1000 → New Query Editor Window** to get a `SELECT` you can edit.

::: info Preview size
A preview returns 100 rows by default. Choose **Query → Preview 20 rows**, **Preview 100 rows** or **Preview 1,000 rows** to change it. The setting is remembered between launches.
:::

## Step 3: Start a query tab

Press **Ctrl+N** (**⌘N** on macOS) or click **New query** in the toolbar. A new, empty tab opens on the sample connection. Every step below replaces the text of this tab, then runs it with **F5** or **Ctrl+Enter**.

::: tip Run part of a script
**F5** and **Ctrl+Enter** run the selection when there is one, otherwise the whole script. Keep earlier steps in the tab and select only the statement you want to run.
:::

## Step 4: SELECT the columns you need

```sql
SELECT OrderID, Customer, City, Product, OrderDate, Status, Total
FROM Sales;
```

**You should see** 60 rows. The status bar shows **Query executed successfully**, the elapsed time in milliseconds and **60 rows**.

## Step 5: Keep delivered orders with WHERE

A report on revenue should count only orders that were delivered.

```sql
SELECT OrderID, Customer, City, Total
FROM Sales
WHERE Status = 'Delivered';
```

**You should see** 30 rows.

::: warning Common mistake: double quotes
In SQLite, `"Delivered"` with double quotes is an identifier, not a string. Write string literals with single quotes: `'Delivered'`.
:::

## Step 6: Summarize per city with GROUP BY

```sql
SELECT City,
       COUNT(*)             AS Orders,
       ROUND(SUM(Total), 2) AS Revenue
FROM Sales
WHERE Status = 'Delivered'
GROUP BY City;
```

**You should see** 5 rows, one per city with delivered orders, each with 6 orders. The order of the rows is not guaranteed yet.

::: warning Common mistake: a column outside GROUP BY
Every column in the `SELECT` list must be either in `GROUP BY` or inside an aggregate such as `COUNT` or `SUM`. Adding `Customer` to the list without grouping by it gives a meaningless value per city.
:::

## Step 7: Rank the cities with ORDER BY

```sql
SELECT City,
       COUNT(*)             AS Orders,
       ROUND(SUM(Total), 2) AS Revenue
FROM Sales
WHERE Status = 'Delivered'
GROUP BY City
ORDER BY Revenue DESC, City;
```

**You should see** this result:

| City | Orders | Revenue |
| --- | --- | --- |
| Querétaro | 6 | 82788 |
| Tijuana | 6 | 33588 |
| Mérida | 6 | 16200 |
| Guadalajara | 6 | 15594 |
| León | 6 | 6598.8 |

The second sort key, `City`, decides the order when two cities have the same revenue. Without the `WHERE` clause, several cities tie.

## Step 8: Build the same report from the base tables with JOIN

The `Sales` view hides the joins. Write them yourself to see where each value comes from: the city is in `Customers`, the price is in `Products` and the quantity and status are in `Orders`.

```sql
SELECT c.City,
       COUNT(*)                            AS Orders,
       ROUND(SUM(o.Quantity * p.Price), 2) AS Revenue
FROM Orders AS o
JOIN Customers AS c ON c.Id = o.CustomerId
JOIN Products  AS p ON p.Id = o.ProductId
WHERE o.Status = 'Delivered'
GROUP BY c.City
ORDER BY Revenue DESC, c.City;
```

**You should see** exactly the same five rows as in step 7.

::: tip Autocompletion works here too
Type `c.` after `FROM Orders AS o JOIN Customers AS c` and SQL Studio lists the columns of `Customers`. See [Write joins with autocompletion](/tutorials/joins-autocomplete).
:::

## Step 9: Compare both versions as two result sets

Put both queries in the tab, one after the other, and press **F5** with nothing selected. Each statement that returns rows becomes its own result set.

**You should see** **1/2** beside the **Results** heading. Use the arrows beside it to switch between the two sets and check that they match.

![The Results heading with the arrows that move between result sets](/screenshots/en/results-sets.png)

Save the tab with **Ctrl+S** (**File → Save as…**) as `revenue-by-city.sql`.

## Step 10: Sort and filter the grid

Go back to the 60-row query of step 4 and run it again. The grid has a bar above it.

1. Click the **Total** column header once: rows sort ascending. Click again: descending. A third click restores the loaded order.
2. Click **Filter loaded rows** and type `monterrey`. The match ignores case and looks in every column.

**You should see** **6 of 60 loaded rows** beside the filter box.

![The result grid sorted by Total in descending order, with text in Filter loaded rows and the matching row count](/screenshots/en/grid-sort-filter.png)

3. Press **Esc** to clear the filter.

::: info Sorting never queries again
Sorting, filtering and totals work on the rows already loaded, at most 1,000 per result set, and never send anything to the database. Numbers sort by value, text ignores case and `NULL` always goes last. Each result set keeps its own sort and filter until the next run.
:::

## Step 11: Total a range of cells

Run the report from step 7 again. In the grid:

1. Click the first **Revenue** cell (`82788`).
2. Hold **Shift** and click the last **Revenue** cell (`6598.8`). You can also use **Shift** with the arrow keys.

**You should see** **Count 5 · Sum 154768.8 · Avg 30953.76 · Min 6598.8 · Max 82788** in the bar above the grid. The sum and average are computed exactly on the decimal text, not with floating point.

![A range of numeric cells selected and the Count, Sum, Avg, Min and Max totals in the bar above the grid](/screenshots/en/grid-summary.png)

## Step 12: Copy and export

With the step 7 result in the grid:

| Action | What you get |
| --- | --- |
| **Ctrl+C** on one cell | The exact value of that cell. |
| **Ctrl+C** on a range | The range with its column names, tab-separated, ready to paste into a spreadsheet. |
| **Copy** in the results bar | The whole current table, following the current sort and filter. |
| **CSV** in the results bar | A save dialog for `Results.csv` with every loaded row, quoted. |
| **JSON** tab, then **Copy JSON** | The loaded rows as an array of objects. |

Open the **JSON** tab to see the report as JSON. Numbers stay numbers, and text stays quoted.

![The JSON view of a result set with the Copy JSON button](/screenshots/en/json-view.png)

::: info Safe for spreadsheets
**Copy** and **CSV** write `NULL` for null values and put an apostrophe before text that looks like a formula, such as `=SUM(A1)`, so a spreadsheet shows the text and never evaluates it.
:::

## Common mistakes

| Symptom | Cause and fix |
| --- | --- |
| **No SQL to execute** in the status bar | The tab is empty, or the selection contains only spaces. Select the statement or clear the selection. |
| `SQLite Error 1: 'no such column: "Delivered" - should this be a string literal in single-quotes?'` in **Messages** | The value was written with double quotes. Use `'Delivered'`. |
| Only part of the script ran | A selection was active. **F5** runs only the selection. |
| A preview replaced your query | Clicking a table opens or reuses a preview tab named after the table, never your own tab. Switch back to your tab in the tab bar. |
| Your changes disappeared after reconnecting | The sample lives in memory. Closing its session discards changes. |
| `SQLite Error 1: 'near "GO": syntax error'` | The sample sends the whole script to SQLite, which has no `GO`. Batch separators work on SQL Server: see [Batches and transactions](/tutorials/batches-transactions). |

## Next steps

- [Connect to LocalDB](/tutorials/localdb) to run the same kind of report on SQL Server.
- [Results, JSON and messages](/run/results) describes every control of the results pane.
- [Query history](/run/history) finds the queries you ran in this tutorial again: press **Ctrl+Shift+H**.
