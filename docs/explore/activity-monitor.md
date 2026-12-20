---
title: Live Activity Monitor
description: Watch a server's sessions and requests refresh every few seconds, follow blocking chains from the head blocker, list Query Store's top queries, and end a session safely, with the permissions each part needs.
---

# Live Activity Monitor

The **Live Activity Monitor** shows what a server is doing right now: who is connected, what each session runs, what it waits for and who blocks whom. It refreshes every few seconds while its tab is on screen.

**What you'll learn**

- How to open the monitor and control its refresh.
- How to read sessions, blocking chains and top queries.
- How to copy or open a session's SQL, and how to end a session safely.
- Which permissions each part needs, and what the monitor never does.

**Prerequisites**

- A connection to SQL Server or Azure SQL Database. The SQLite sample has no sessions to watch.
- To see other sessions: `VIEW SERVER STATE` on SQL Server 2019 and earlier, `VIEW SERVER PERFORMANCE STATE` (or `VIEW SERVER STATE`) on SQL Server 2022 and later, or `VIEW DATABASE STATE` on Azure SQL Database. See [Permissions](#permissions).

::: tip Report or monitor?
The **Activity Monitor** report under **View** runs one snapshot of the running requests in an editor tab. The **Live Activity Monitor** refreshes on its own, includes sleeping sessions that hold transactions, and draws the blocking chains. See [Explorer reports](/explore/reports).
:::

## Open the monitor

Press **Ctrl+Shift+A**, or choose **Connection → Live Activity Monitor**. A tab named **Activity Monitor** opens on the current connection. If the connection already has one, SQL Studio switches to it.

![The Live Activity Monitor listing sessions with their login, host, program, database, status, wait and SQL](/screenshots/en/activity-monitor.png)

::: info About these pictures
The sessions in these pictures are made up for the documentation. Logins such as `app_reporting` and hosts such as `app-server-01` are not real.
:::

## Control the refresh

| Control | What it does |
| --- | --- |
| **Every 2 s**, **5 s**, **10 s** | How often the monitor refreshes. 5 seconds by default. |
| **Pause** / **Resume** | Stops or restarts the automatic refresh. The rows stay on screen. |
| **Refresh** (or **F5**) | Refreshes now, and resumes a paused monitor. |

The right side of the toolbar says when the rows were last updated, or why they are not:

- **Paused**: you paused the monitor.
- **Paused while a query runs**: the connection is running something else. See [One operation per connection](#one-operation-per-connection).

The monitor refreshes only while its tab is on screen. On another tab, another connection or behind a dialog, it waits.

## Sessions

**Sessions** lists the sessions on the server, except SQL Studio's own session on this connection, which is never shown. It includes the system sessions involved in blocking. Blocked sessions come first, tinted.

| Column | Meaning |
| --- | --- |
| **Session** | The session id. |
| **Login**, **Host**, **Program** | Who connected, from which computer and with which application. The client reports host and program names, so they can be inaccurate. |
| **Database** | The database the request or session uses. |
| **Status** | `running`, `runnable`, `suspended` (waiting) or `sleeping` (connected, no request). |
| **Command** | What the request is doing, such as `SELECT` or `UPDATE`. |
| **Wait** | The wait type and how long the request has waited, such as `LCK_M_U · 48.2 s`. |
| **Blocked by** | The session that blocks this one. |
| **CPU**, **Reads**, **Elapsed** | CPU time in milliseconds, logical reads, and the running request's elapsed time. |
| **SQL** | The first line of the batch the client sent, or of the running statement of a procedure call. A sleeping session shows its last batch. |

When the pane is narrow, **Host**, **Program**, **Command**, **CPU**, **Reads** and **Elapsed** give way first.

## Blocking chains

**Blocking** shows only the sessions involved in blocking, as a tree. Each chain starts with its **head blocker**, marked with a lock, and lists the sessions that wait behind it, one level per hop. **Waiting** counts the sessions behind each one, directly or not. The chain with the most sessions waiting comes first.

![The Blocking view: a head blocker with the sessions that wait behind it](/screenshots/en/activity-blocking.png)

A head blocker is often a **sleeping** session with an open transaction: an application that started a transaction and never committed it. Its **SQL** column shows the last batch it sent.

Special cases:

- A blocker the list does not show, such as SQL Studio's own session or a session your login cannot see, still heads its chain, named **SQL Studio's own session** or **Not listed**.
- Sessions that block each other in a cycle are shown once, marked **cycle**, starting from the lowest session id.
- A parallel query that reports itself as its blocker is not a chain.

## Top queries

**Top queries** lists the 50 queries with the most total **CPU**, **Duration** or logical **Reads** in Query Store over the last 24 hours, in the current database. Choose the order with the buttons in the toolbar.

| Column | Meaning |
| --- | --- |
| **Query** | Query Store's query id. |
| **Executions** | How many times it ran. |
| **CPU (ms)**, **Duration (ms)**, **Logical reads** | Totals over all its plans and executions. |
| **Last run (UTC)** | When it last ran. |
| **SQL** | The first line of its text. |

Query Store must be on for the database. When it is off, the monitor says so: turn it on with `ALTER DATABASE … SET QUERY_STORE = ON`.

## Copy or open a session's SQL

Select a row, then:

- **Copy SQL**, or **Ctrl+C**, copies its full SQL text.
- **Open SQL in new tab** inserts it in a new query tab. **SQL Studio never runs it.** Review it, and run it yourself if you mean to.

Use the arrow keys, **Page Up**, **Page Down**, **Home** and **End** to move through the list.

## End a session

Ending a session stops its running statement and rolls back its open transaction. Use it for a session that blocks others and that you know can be stopped.

1. Select the session in **Sessions** or **Blocking**.
2. Choose **Kill session…**.
3. Check the confirmation. It names the session id, login, host, program, database, status and open transactions.
4. Choose **End session**, or **Cancel**.

![The confirmation before ending a session, with its login, host, program and database](/screenshots/en/activity-kill-confirm.png)

On a **Production** connection, SQL Studio asks once more, with the Production badge and the server and database, before anything is sent:

![The second confirmation on a Production connection](/screenshots/en/activity-kill-production.png)

SQL Studio refuses to end:

- **Its own session.** *This is SQL Studio's own session.*
- **System sessions**: session id 50 or lower, or not a user process. *System sessions cannot be ended from SQL Studio.*

### How SQL Studio ends a session safely

`KILL` cannot take a variable, so its statement is built from the session id. SQL Studio builds it only from a whole number:

1. The app sends the session id as a JSON number, with the login and login time it showed you.
2. The driver accepts only a JSON number holding a whole number from 51 to 32767. Text, a fraction or an exponent is refused with *Choose a session to end: a whole number from 51 to 32767.*
3. Before `KILL`, the driver checks on the server, with parameters, that the session is not its own, that it is a user process, and that it still has the same login and login time. A session id that a new connection reused since you looked is refused with *Session N now belongs to another connection.*
4. Only then does it run `KILL N;`.

## One operation per connection

A connection runs one operation at a time. The monitor's refreshes are short read-only queries on the connection's own session:

- While a query, a plan, an export or a transaction command runs on the connection, the monitor skips its refresh and says **Paused while a query runs**.
- When you run a query while a refresh is in flight, the refresh makes way: SQL Studio cancels it and starts your query right away. The Production guard still applies to your query.
- The monitor starts no transaction. Its queries are single `SELECT` statements.

For a monitor that keeps refreshing during a long query, open a second connection to the same server and open the monitor there.

## Permissions

| Part | Needs |
| --- | --- |
| Other sessions in **Sessions** and **Blocking** | `VIEW SERVER STATE` (SQL Server 2019 and earlier), `VIEW SERVER PERFORMANCE STATE` or `VIEW SERVER STATE` (SQL Server 2022 and later), `VIEW DATABASE STATE` (Azure SQL Database) |
| **Top queries** | `VIEW DATABASE STATE` in the database |
| **Kill session…** | `ALTER ANY CONNECTION` on SQL Server, `KILL DATABASE CONNECTION` on Azure SQL Database |

Without the permission to see other sessions, SQL Server shows only your own, which the monitor hides. The monitor checks the permission first and says *Only your own sessions are visible: this login lacks VIEW SERVER STATE (VIEW DATABASE STATE on Azure SQL Database).* On Azure SQL Database, the monitor covers the connections to the current database.

## What the monitor reads

Every query is fixed, read-only SQL with parameters. The sessions come from `sys.dm_exec_sessions`, `sys.dm_exec_requests`, `sys.dm_exec_sql_text` and `sys.dm_exec_input_buffer`, at most 500 sessions and the first 65,536 characters of each one's SQL. The top queries come from the Query Store views `sys.query_store_runtime_stats`, `sys.query_store_plan`, `sys.query_store_query` and `sys.query_store_query_text`. Nothing the monitor shows is saved.

## Troubleshooting

| What you see | What it means |
| --- | --- |
| *The Activity Monitor needs SQL Server.* | The SQLite sample has no sessions. Connect to a server. |
| An empty **Sessions** list | No other sessions, or no permission to see them. Look for the permission note. |
| **Paused while a query runs** | The connection runs something else. The monitor resumes by itself. |
| *Session N has ended, or this login cannot see it.* | The session ended before the kill, or the login cannot see it. |
| *Session N now belongs to another connection.* | The id was reused. Refresh and check again. |
| A permission error on **Kill session…** | The login lacks `ALTER ANY CONNECTION` or `KILL DATABASE CONNECTION`. |

## Next steps

- [Explorer reports](/explore/reports)
- [Transactions](/run/transactions)
- [Security and privacy model](/security)
