---
title: Agent tasks
description: Let the assistant inspect your schema and run verified read-only queries for one approved task, follow its Activity, understand its limits and validator, and allow a change for a single reviewed block.
---

# Agent tasks

In **Agent** mode, the assistant does the work instead of only writing SQL. For one task you approve, it searches your schema, inspects tables and their real foreign keys, writes `SELECT` statements, has SQL Studio verify and run them, corrects them when they fail and answers from the results. Every query it runs is a read that SQL Studio checked first. Changes to data always need a separate review of the exact SQL.

**Prerequisites**

- A connection to SQL Server, Azure SQL Database or the SQLite sample. Agent tasks run on the tab's connection.
- A provider set up and ready. See [Set up the assistant](/ai/).
- A database account with only the permissions you need. SQL Server's own permissions apply to every query.

## Run a task

1. Open the table or view you want to work with, or any query tab. Check the database shown next to **Agent** at the top of the chat. To share SQL, check **Attach current tab** or select some SQL to **Attach selection**.
2. Select **Agent** and describe the task, for example: *Show the first five orders and customers in separate grids, then join them using the actual foreign key.* Press **Send**.
3. **Allow this task?** opens. Review it (see [The task approval](#the-task-approval)) and choose **Allow reads**.
4. Follow the work in **Activity**. Each successful read gets its own grid in **Results**, and a short preview appears in the chat. The editor keeps your script.

![An agent task with its Activity expanded, read previews and the final answer](/screenshots/en/ai-agent-task.png)

## The task approval

![The Allow this task? dialog with the two modes and the sharing option](/screenshots/en/ai-approval.png)

**Allow this task?** shows what the task will touch and what it may do:

| Part | What to check |
| --- | --- |
| First line | The database and server (or **SQLite** for the sample). |
| Second line | The provider, the model and the tab. |
| **Ask · inspect schema** | *Find tables and keys. Check SQL without retrieving rows.* The button becomes **Use schema**. |
| **Agent · allow read-only queries** | *Inspect schema and run up to eight verified SELECTs.* The button becomes **Allow reads**. |
| **Share up to 5 rows × 6 columns per result for analysis** | Off by default. Lets the model see a small preview of each result. With a plan attached, it also covers the plan's row counts and parameters. |
| Notes | *Without sharing, the model sees schema, diagnostics and rough counts.* and *Up to 12 model calls in 10 min. Changes need separate approval.* |

**Allow reads** grants permission for this task alone. The next message asks again. The approval also belongs to this tab, connection and database: if any of them changes before the task starts, nothing runs.

::: info Who decides
The model can only *ask* SQL Studio to search, describe or read. It never holds database credentials, cannot approve anything and cannot turn a read into a write. SQL Studio performs each step on your connection and refuses anything outside the rules below.
:::

## What the agent can do

| Step | What it does | Limits |
| --- | --- | --- |
| **Search** | Finds tables and views whose name, or one of whose columns, contains a term. | Up to 40 matches per search. |
| **Describe** | Reads the columns of tables or views, with data types, primary key columns and declared, enabled foreign keys in both directions. | Up to 4 names per request and 16 objects per task. |
| **Read** | Runs one verified `SELECT`. | Up to 8 read attempts per task. |

When the task starts, SQL Studio reads the list of tables and views of the current database. It then inspects up to four objects right away: the table or view previewed in this tab first, then objects named in your message, the recent conversation or the attachment.

## What an agent read may reference or call

SQL Studio checks every read on your computer before the server sees it. On SQL Server it parses the statement with the T-SQL parser and accepts it only if:

| Rule | Details |
| --- | --- |
| One statement | Exactly one `SELECT`, without `INTO`. A request with several `SELECT` statements is split into separate reads when each one passes on its own. |
| Read-only `WITH` | Common table expressions are allowed. A CTE can be referenced only after it is declared in the same query. |
| Inspected objects only | Every table or view must be schema-qualified, exist in the current database and be inspected. SQL Studio inspects it automatically when needed, up to 16 per query. |
| Plain table sources | Tables, views, joins and derived tables. No table-valued functions, `OPENROWSET`, `OPENQUERY`, `OPENDATASOURCE`, bulk sources, other databases or linked servers. |
| No hints or side effects | No table or query hints, variables, `NEXT VALUE FOR` or method calls. |
| Listed functions only | Aggregate (`COUNT`, `COUNT_BIG`, `SUM`, `AVG`, `MIN`, `MAX`, `STRING_AGG` …), window and ranking (`ROW_NUMBER`, `RANK`, `LAG`, `LEAD` …), string (`LEN`, `SUBSTRING`, `REPLACE`, `CONCAT`, `FORMAT` …), date (`GETDATE`, `DATEADD`, `DATEDIFF`, `EOMONTH`, `DATETRUNC` …), math (`ABS`, `ROUND`, `POWER` …), conversion (`CAST`, `CONVERT`, `TRY_CAST`, `PARSE` …), logic (`ISNULL`, `COALESCE`, `IIF`, `CHOOSE` …) and JSON (`JSON_VALUE`, `JSON_QUERY`, `ISJSON` …), plus `NEWID`, `CHECKSUM` and `HASHBYTES`. |

Functions that return metadata, security or session details, such as `DB_NAME`, `OBJECT_DEFINITION`, `CURRENT_USER` or `LOGINPROPERTY`, and calls that send values to external models or services are refused **by name**, so the model can replace them.

Then SQL Server binds the statement with `sp_describe_first_result_set`, which checks every table and column name **without running it**. Only after that does SQL Studio run the read. Each read can take up to 90 seconds.

On the SQLite sample, SQLite prepares the statement and SQL Studio accepts it only if it reads tables of `main`, is a single read-only statement and calls no file or extension functions.

### When a read is rejected

A rejected read returns a short diagnostic to the model, never the server's message text:

| Diagnostic | Meaning |
| --- | --- |
| `SQL Server 207`, `209` or `4104` | Unknown or ambiguous column or alias. The model is told to inspect the exact columns and keys. |
| `SQL Server 208` | Object not found. The model is told to search for a visible schema-qualified name. |
| `SQL Server 229` | Permission denied. The model is told to stop and explain the missing access. |
| A refused function | `DB_NAME is not available in agent reads…`, with the allowed families. |

If a read fails *while* returning rows (for example a conversion error on one value), the model gets a generic message unless you chose to share results, because such an error can depend on your data. Repeating a query that was already tried is blocked and does not count as an attempt.

## Limits of a task

| Limit | Value |
| --- | --- |
| Model calls | 12 per task. The last one is reserved for the final answer: once the task reaches its call or read limit, the model must finish and any further request is blocked. |
| Read attempts | 8 per task, including reads that fail validation. |
| Time | 10 minutes per task. |
| Objects inspected | 16 per task. |

Each model call, including retries, can count against your plan or API quota.

## Activity

**Activity** at the top of each answer lists what really happened. While the task runs it is expanded. Afterwards, click it to expand or collapse. The stages are:

| Stage | Meaning |
| --- | --- |
| **Checking sign-in** | SQL Studio confirms the subscription client is signed in. |
| **Read catalog** | It reads the list of tables and views. |
| **Search tables and columns**, **Matches** | A search and what it found. |
| **Inspect columns**, **Columns**, **Foreign keys** | An object was described. |
| **Model call** | A call to the model, such as `3/12 · ‹model›`. |
| **Validate SQL** | A read is being checked. |
| **Run SQL** | The exact SQL that ran. |
| **Rows returned** | How many rows it returned (`+` when cut at the display limit). |
| **Revise query** | A read was rejected and the model got a diagnostic. |
| **Blocked action** | A request was outside the rules or the limits. |
| **Retrying response** | The provider's reply was cut off and SQL Studio asked again. |
| **Preparing answer** | The final, reserved model call. |
| **Task incomplete** | The task stopped before an answer, with the reason. |

The bottom of the panel shows the current stage and the elapsed time.

### Retries

If the provider cuts off a reply, or a reply ends inside an unfinished code block, SQL Studio discards the whole reply without running any of it and asks for a shorter, complete step. It does this up to twice per task. Completed reads and their grids stay. If the reply is cut a third time, the task ends with *The AI response was interrupted. Incomplete SQL was discarded.*

### The final answer

The answer is the model's text. If SQL ran that the answer does not quote, SQL Studio appends an **Executed SQL** section with it. If the model attempted reads but none ran, the answer starts with **No query was executed. Review Activity.** If the task hits a limit before answering, the answer says so, with the number of completed reads and *Review Activity before continuing.*

### Stop

Press **Stop** in the chat to cancel a running task. The task ends with **Task stopped.** Reads that already finished keep their grids.

## What the model learns from a read

Without sharing, the model receives the SQL that ran, the column names and a rough row count: none, one, several, or the display limit. It never receives row values or the exact count. A count query returns one row, so the model knows only that there is one row; the number itself appears in SQL Studio.

With **Share up to 5 rows × 6 columns per result for analysis**, it also receives the exact number of rows and up to five rows and six columns of each result, with values over 96 characters shortened. See [Privacy](/ai/privacy).

## Fix with Agent {#fix-with-agent}

When a `SELECT` or `WITH` query you ran from the chat fails, **Fix with Agent** appears at the bottom of the panel (the message box must be empty). It fills the box with *Inspect the real columns and relationships. Fix this failed query and run the corrected SELECT to answer my question.* followed by the failed SQL, and opens **Allow this task?** with **Agent · allow read-only queries** selected. Approve it to let the agent inspect the schema, correct the query and run it.

## Allow changes for this block only {#allow-changes-for-this-block-only}

A task can only read. When you need a change, ask for it: the assistant shows the SQL in an ordinary block for manual review. To run it:

1. Click **Run** on the block. **Allow this query?** opens.
2. In Agent mode the review has **Allow changes for this block only**. Check it. The access level changes from **Read only** to **Read and write**, in red.
3. Read the whole SQL, scroll to the end and click **Allow once**.

The permission covers this block, once. The block runs as written, batch by batch, on the current session. On the SQLite sample, `ATTACH`, `DETACH`, `PRAGMA` and `load_extension` stay refused even with changes allowed. The task approval itself never permits writes, and a write can never be requested as a read.

::: danger Review changes like your own scripts
A block with changes runs without the [Production guard](/run/production): this review is the confirmation. Check the server and database at the top of the dialog, prefer a transaction, and keep a backup. See [Transactions](/run/transactions).
:::

## Examples, from simple to complex

### 1. One table (sample)

On the SQLite sample, ask *Show the first five orders.* A typical read:

```sql
SELECT * FROM main.Orders ORDER BY Id LIMIT 5;
```

Activity shows **Read catalog**, **Inspect columns** for `main.Orders`, a **Model call**, **Validate SQL**, **Run SQL** and **Rows returned** `5`.

### 2. A count you can see but the model cannot

Ask *How many orders are pending?* without sharing:

```sql
SELECT COUNT(*) AS total FROM main.Orders WHERE Status = 'Pending';
```

The grid shows the number. The model only learns that the result has one row, so its answer points you to the grid. Approve the task with the sharing option if you want the model to state the number.

### 3. Two tables and a join through the real foreign key (sample)

Ask *Show the first five orders and customers in separate grids, then join them using the actual foreign key.* The agent inspects `main.Orders` and `main.Customers`. **Foreign keys** shows the declared key, `main.Orders.CustomerId -> main.Customers.Id`. It then runs three reads, each with its own grid:

```sql
SELECT * FROM main.Orders ORDER BY Id LIMIT 5;
```

```sql
SELECT * FROM main.Customers ORDER BY Id LIMIT 5;
```

```sql
SELECT o.Id AS OrderId, o.OrderDate, c.Name AS Customer
FROM main.Orders AS o
JOIN main.Customers AS c ON c.Id = o.CustomerId
ORDER BY o.Id
LIMIT 5;
```

Use the arrows beside **Results** to move between the grids.

### 4. A correction (SQL Server)

On the practice database from [Execution plans](/performance/plans#a-practice-database), ask *List the five most recent orders with the customer's name.* If the model first guesses a column that does not exist, such as `o.Date`, Activity shows **Revise query** with `SQL Server 207. Unknown or ambiguous column or alias…`, then a corrected read:

```sql
SELECT TOP (5) o.OrderId, o.OrderDate, c.Name
FROM dbo.Orders AS o
JOIN dbo.Customers AS c ON c.CustomerId = o.CustomerId
ORDER BY o.OrderDate DESC, o.OrderId DESC;
```

### 5. An analysis with shared values (SQL Server)

Ask *Which five customers spent the most in November 2026, and what share of the month's revenue is that?* Approve with **Share up to 5 rows × 6 columns per result for analysis** so the model can read the totals:

```sql
SELECT TOP (5) c.CustomerId, c.Name, SUM(o.Total) AS Spent
FROM dbo.Orders AS o
JOIN dbo.Customers AS c ON c.CustomerId = o.CustomerId
WHERE o.OrderDate >= '2026-11-01' AND o.OrderDate < '2026-12-01'
GROUP BY c.CustomerId, c.Name
ORDER BY Spent DESC;
```

```sql
SELECT SUM(Total) AS MonthRevenue
FROM dbo.Orders
WHERE OrderDate >= '2026-11-01' AND OrderDate < '2026-12-01';
```

## Troubleshooting

| Message or problem | What to do |
| --- | --- |
| **Wait for the current query.** | The connection is busy. A task needs the idle connection, and other queries wait while it runs. |
| **Task stopped.** | You pressed **Stop**, the database changed or the session closed. |
| *The task limit was reached.* | The task used its calls or reads. Ask a narrower question, or continue in a new message. |
| *The database task timed out.* | The task ran for 10 minutes. Split it. |
| *The assistant could not finish. Check access, the model and the connection.* | Something failed after some reads. Check **Activity**. |
| Reads keep failing with `208` | The objects are in another schema or database, or you cannot see them. |
| `229` | Your account lacks `SELECT` on an object. |
| **No query was executed. Review Activity.** | Every read was refused. Check the **Revise query** and **Blocked action** steps. |

## Next steps

- Read exactly what each provider receives in [Privacy](/ai/privacy).
- Write SQL with schema help in [Ask mode](/ai/ask).
- Follow the [Run an Agent task](/tutorials/agent-task) tutorial.
