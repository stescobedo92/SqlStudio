---
title: Your first query
description: Learn SQL Studio on the built-in SQLite sample, from a one-table SELECT to joins, several result sets and server messages.
---

# Your first query

The local sample is an in-memory SQLite database with 60 fictional sales. It needs no server, so it is the quickest way to learn how SQL Studio runs a script and shows its results. Every query on this page works on the sample as written.

**What you'll learn**

- What the sample contains.
- How to run a whole script or only the selected part.
- How to filter, sort, group and join.
- How SQL Studio shows several result sets and how to read **Messages**.

## 1. Open the sample

Start SQL Studio. Object Explorer lists **Local sample (SQLite)** with its **Tables** and **Views** folders open. The first tab, `Sales.sql`, holds this query, and SQL Studio runs it as soon as the sample connects:

```sql
-- Recent sales by customer
SELECT OrderID, Customer, City, Product,
       OrderDate, Status, Total
FROM Sales
ORDER BY OrderID DESC;
```

![The local sample in SQL Studio: the Sales.sql tab with the recent sales query and 60 rows in the grid](/screenshots/en/overview.png)

The status bar at the bottom shows the outcome, the time in milliseconds and the number of rows: **60 rows**.

::: tip The sample is missing
If you deleted the sample connection, choose **Connection → Open local sample** to bring it back.
:::

## 2. Get to know the data

The sample has three tables and one view.

| Object | Columns | Rows |
| --- | --- | --- |
| `Customers` (table) | `Id`, `Name`, `City` | 10 |
| `Products` (table) | `Id`, `Product`, `Price` | 5 |
| `Orders` (table) | `Id`, `CustomerId`, `ProductId`, `Quantity`, `OrderDate`, `Status` | 60 |
| `Sales` (view) | `OrderID`, `Customer`, `City`, `Product`, `OrderDate`, `Status`, `Total` | 60 |

`Orders.CustomerId` references `Customers.Id` and `Orders.ProductId` references `Products.Id`. `Sales` joins the three tables and computes `Total` as the quantity times the price. Order dates run from 2026-10-20 to 2026-12-18 and are stored as `YYYY-MM-DD` text. `Status` is `Delivered`, `Shipped` or `Pending`.

::: info SQLite syntax
The sample runs SQLite, not T-SQL. Use `LIMIT` instead of `TOP`, and `strftime` instead of `DATEPART`. Everything you learn about the editor and the results works the same way on SQL Server.
:::

## 3. Select one table

Open a new tab with **New query** in the toolbar or **Ctrl+N**. Type this query and press **F5**:

```sql
SELECT * FROM Customers;
```

The grid shows ten customers. The `#` column numbers the rows in the order they arrived.

| Id | Name | City |
| --- | --- | --- |
| 1 | Ana Torres | Monterrey |
| 2 | Luis Herrera | Guadalajara |
| 3 | Sofía Vargas | Puebla |
| … | … | … |
| 10 | Raúl Flores | Tijuana |

**F5**, **Ctrl+Enter** and the **Execute** button all do the same thing: they run the selection if there is one, otherwise the whole script.

## 4. Filter and sort

Add a `WHERE` clause to keep some rows and `ORDER BY` to sort them on the database side:

```sql
SELECT OrderID, Customer, Product, Total
FROM Sales
WHERE Status = 'Pending' AND Total > 5000
ORDER BY Total DESC;
```

| OrderID | Customer | Product | Total |
| --- | --- | --- | --- |
| 1046 | Andrea Luna | Monitor | 20697 |
| 1026 | Andrea Luna | Monitor | 13798 |
| 1070 | Valeria Mendoza | Camera | 8397 |
| 1066 | Andrea Luna | Monitor | 6899 |
| 1050 | Valeria Mendoza | Camera | 5598 |

Dates are text in `YYYY-MM-DD` form, so they compare and sort correctly as strings:

```sql
SELECT Id, OrderDate, Status
FROM Orders
WHERE OrderDate >= '2026-12-10'
ORDER BY OrderDate DESC;
```

This returns nine orders, from 1084 on 2026-12-18 down to 1076 on 2026-12-10.

::: tip
You can also click a column header in the grid to sort the rows that are already loaded, without running the query again. See [Work with results](/run/results).
:::

## 5. Group and aggregate

This is the query from the README. It counts the orders per city and adds up their totals:

```sql
SELECT City, COUNT(*) AS Orders, ROUND(SUM(Total), 2) AS Revenue
FROM Sales
GROUP BY City
ORDER BY Revenue DESC;
```

| City | Orders | Revenue |
| --- | --- | --- |
| Querétaro | 6 | 82788 |
| Chihuahua | 6 | 82788 |
| Tijuana | 6 | 33588 |
| Mexico City | 6 | 33588 |
| Mérida | 6 | 16200 |
| Monterrey | 6 | 16200 |
| Toluca | 6 | 15594 |
| Guadalajara | 6 | 15594 |
| Puebla | 6 | 6598.8 |
| León | 6 | 6598.8 |

![The README query in a new tab, with ten cities, their orders and revenue in the grid](/screenshots/en/sample-query.png)

Cities with the same revenue can appear in either order. Add a second sort key such as `ORDER BY Revenue DESC, City` when the order matters.

Group by month with `strftime`:

```sql
SELECT strftime('%Y-%m', OrderDate) AS Month,
       COUNT(*) AS Orders,
       ROUND(SUM(Total), 2) AS Revenue
FROM Sales
GROUP BY Month
ORDER BY Month;
```

| Month | Orders | Revenue |
| --- | --- | --- |
| 2026-10 | 12 | 71785.7 |
| 2026-11 | 30 | 154768.8 |
| 2026-12 | 18 | 82983.1 |

## 6. Join tables

The `Sales` view hides the joins. Write them yourself to see how the tables relate:

```sql
SELECT o.Id, c.Name, p.Product, o.Quantity, o.OrderDate
FROM Orders AS o
JOIN Customers AS c ON c.Id = o.CustomerId
JOIN Products AS p ON p.Id = o.ProductId
WHERE c.City = 'Monterrey'
ORDER BY o.OrderDate DESC;
```

| Id | Name | Product | Quantity | OrderDate |
| --- | --- | --- | --- | --- |
| 1084 | Ana Torres | Keyboard | 1 | 2026-12-18 |
| 1074 | Ana Torres | Keyboard | 2 | 2026-12-08 |
| 1064 | Ana Torres | Keyboard | 3 | 2026-11-28 |
| 1054 | Ana Torres | Keyboard | 1 | 2026-11-18 |
| 1044 | Ana Torres | Keyboard | 2 | 2026-11-08 |
| 1034 | Ana Torres | Keyboard | 3 | 2026-10-29 |

While you type `c.` or `p.`, SQL Studio suggests the columns of the table behind each alias. See [Autocompletion](/editor/autocomplete).

Combine a join with grouping and `HAVING`:

```sql
SELECT p.Product,
       SUM(o.Quantity) AS Units,
       ROUND(SUM(o.Quantity * p.Price), 2) AS Revenue
FROM Orders AS o
JOIN Products AS p ON p.Id = o.ProductId
GROUP BY p.Product
HAVING SUM(o.Quantity) > 0
ORDER BY Revenue DESC;
```

| Product | Units | Revenue |
| --- | --- | --- |
| Monitor | 24 | 165576 |
| Camera | 24 | 67176 |
| Keyboard | 24 | 32400 |
| Headphones | 24 | 31188 |
| Mouse | 24 | 13197.6 |

## 7. Run several statements

A script can hold several statements. Each `SELECT` becomes its own result set:

```sql
SELECT COUNT(*) AS Customers FROM Customers;

SELECT Product, Price FROM Products ORDER BY Price DESC;

SELECT Status, COUNT(*) AS Orders
FROM Orders
GROUP BY Status
ORDER BY Orders DESC;
```

Press **F5**. The results pane shows **1/3** beside the tabs. Use the arrows on either side to move between the three result sets.

![The results pane with three result sets and the arrows that move between them](/screenshots/en/results-sets.png)

To run only one statement, select it with the mouse or **Shift** and the arrow keys, then press **F5**. Only the selected text runs.

::: warning GO on the sample
On SQL Server, a line with `GO` separates batches. The sample sends the whole script to SQLite in one piece, and SQLite does not know `GO`. Separate statements on the sample with semicolons. See [Editing basics](/editor/#batches-with-go).
:::

## 8. Change data and read Messages

The sample lives in memory, so you can change it safely:

```sql
UPDATE Orders
SET Status = 'Delivered'
WHERE Status = 'Pending';
```

This statement returns no rows, so SQL Studio opens the **Messages** tab. It ends with **Query completed · 15 rows affected**, and the status bar shows the same line.

Now make a mistake on purpose:

```sql
SELECT Nme FROM Customers;
```

The status bar turns red and **Messages** shows the error from SQLite, which names the unknown column `Nme`.

On SQL Server, **Messages** also collects the output of `PRINT` and other informational messages, and an error can offer **Go to line**. See [Run queries](/run/).

::: tip Reset the sample
Your changes last until the sample session closes. To start over with the original data, right-click **Local sample (SQLite)**, choose **Disconnect**, then double-click it to connect again.
:::

## Troubleshooting

| Symptom | Cause and fix |
| --- | --- |
| **No SQL to execute** in the status bar | The editor or the selection is empty. Type a query or clear the selection. |
| An error that mentions `GO` or `TOP` | The sample uses SQLite syntax. Use semicolons and `LIMIT`. |
| **Execute** is gray | The connection is busy or disconnected. Wait, press **Esc** to cancel, or double-click the connection to reconnect. |

## Next steps

- [Take the interface tour](/guide/interface).
- [Connect to SQL Server](/connect/) to run T-SQL.
- Learn more about [running queries](/run/) and [working with results](/run/results).
