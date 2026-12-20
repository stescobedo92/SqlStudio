---
title: Chart results
description: Turn the loaded rows of a result into a bar, line, area, pie or scatter chart that follows the grid's sort and filter, with exact totals, a readout of every value and Copy chart data.
---

# Chart results

The **Chart** tab draws the current result set as a bar, horizontal bar, line, area, pie or scatter chart. It reads the rows the grid already loaded, in the order and with the filter the **Results** tab shows, so it never queries the server again. Totals are exact decimals, the same as the grid's range summary.

**What you'll learn**

- How to open a chart and choose its type, columns and aggregation.
- How the chart follows the grid, and what it leaves out.
- How to read values, copy the chart's data and where the limits are.

**Prerequisites**

- A query whose result has at least one numeric column. Any connection works, including the SQLite sample.

## Open a chart

1. Run a query, for example on the sample:

   ```sql
   SELECT City, COUNT(*) AS Orders, ROUND(SUM(Total), 2) AS Revenue
   FROM Sales
   GROUP BY City
   ORDER BY Revenue DESC;
   ```

2. Click the **Chart** tab beside **Results**, **JSON**, **Messages** and **Plan**, or choose **View → Chart**.
3. Choose the columns in the bar above the chart. Here, **Y** is **Revenue**.

![Revenue by city as bars, with the readout of the first city](/screenshots/en/chart-bar.png)

The first chart puts the first text column on **X** and the first numeric column on **Y**. When the X values repeat, it sums them; when they are dates, it draws a line.

## Choose the chart

The bar above the chart has four menus:

| Menu | Choices |
| --- | --- |
| Chart type | **Bar**, **Horizontal bar**, **Line**, **Area**, **Pie**, **Scatter** |
| **X** | Any column: text, numbers or dates |
| **Y** | One or more numeric columns. The menu stays open so you can pick several. |
| Aggregation | **No aggregation**, **Sum**, **Average**, **Count**, **Minimum**, **Maximum** |

![The chart type menu above a bar chart](/screenshots/en/chart-options.png)

| Type | Best for | Notes |
| --- | --- | --- |
| **Bar** | Comparing categories | Bars grow from zero, at most 24 pixels thick. Several Y columns sit side by side. |
| **Horizontal bar** | Categories with long names | The names read from the left. |
| **Line** | Change over a sequence, such as dates | On a number or date X axis, points sit at their value and connect from left to right. |
| **Area** | A line whose size from zero matters | The area starts at zero. |
| **Pie** | Parts of one whole | One Y column, positive values only. Above 8 slices it warns and groups the smallest as **Other**. |
| **Scatter** | Two numeric columns | Up to three Y columns, so every color stays distinct. |

All Y columns share one value axis. When two columns have very different sizes, such as a count and a revenue, chart them one at a time.

### Aggregation

When several rows share an X value, the aggregation turns them into one point:

| Aggregation | Value of each point |
| --- | --- |
| **No aggregation** | Every row is its own point. |
| **Sum** | The exact sum of the Y values. |
| **Average** | The exact average, with up to six more decimals than the values have. |
| **Count** | How many Y values are numbers. |
| **Minimum** / **Maximum** | The smallest or largest Y value, as written. |

Sums and averages are exact decimals: `10.10` plus `1E+2` is `110.10`, never `110.09999`. A total too large to add up exactly, beyond 38 digits, is left out and named above the chart.

## The chart follows the grid

The chart uses the rows the **Results** tab shows, in its order:

- **Sort** a column in **Results**, and categories follow the new order. On a number or date axis, points keep their place by value.
- **Filter loaded rows**, and only the matching rows are charted.
- A chart never queries the server again. It uses the loaded rows only, at most 1,000 per result set: when a result was cut at 1,000 rows, the chart says so.

Above the chart a line counts the rows it used and what it left out:

| Note | Meaning |
| --- | --- |
| **values skipped: NULL or not a number** | Y cells that are NULL, or that the driver did not return as numbers. |
| **rows without X left out** | Rows whose X value is NULL. |
| **values of zero or less left out of the pie** | A slice cannot show them. Use bars. |
| **only the first 1,000 rows were loaded** | The result was truncated. Aggregate on the server for complete totals. |

Each result set keeps its own chart while its columns stay the same. Another query starts from a first chart.

## Read the values

Point at a bar, a point or a slice to see its readout: the X value, then every series with its exact value. Click to keep the readout shown, and click again to hide it. With the chart focused, **←** and **→** move from point to point, and **Home** and **End** jump to the ends. On a pie, the legend lists every slice with its value and share.

![Daily revenue and its 7-day average as two lines on a date axis](/screenshots/en/chart-line.png)

Labels and ticks follow the interface language: `12,345.6` in English, `12 345,6` in Spanish, and compact values such as `25K` or `25 mil` once an axis reaches 10,000. Dates show as `Nov 4` or `4 nov`.

Colors come from a palette checked for color vision deficiencies in both themes, assigned in a fixed order. A legend names the series whenever there are two or more, and the readout and **Copy chart data** give every value as text, so no value depends on color alone.

## Copy chart data

**Copy chart data**, at the right of the tabs, copies what the chart plots: the X column, then one column per series, with exact values and `NULL` where a point has none. With the chart focused, **Ctrl+C** does the same, and **Query → Export to CSV…** saves the same table as `Results.csv`.

The copy uses the same table writer as **Copy** and **CSV**, so formula-like text is neutralized for spreadsheets. See [Exports](/security#exports).

**Save as PNG** is not available: the window cannot draw a chart off screen. Take a screenshot, or copy the data and chart it in a spreadsheet.

## Next steps

- [Work with results](/run/results): sort, filter and summarize the grid the chart follows.
- [Limits](/reference/limits#charts): how many series, slices and categories a chart draws.
