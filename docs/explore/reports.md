---
title: Explorer reports
description: What each Object Explorer report shows, the catalog view or DMV it reads, and the SQL Server permissions it needs, from object details and running requests to Query Store and Extended Events.
---

# Explorer reports

Object Explorer includes read-only reports about the active database and its server: object details, running requests, diagrams and foreign keys, external resources, Query Store, Extended Events, files and security. Each report is a fixed, bounded `SELECT` over a catalog view or a dynamic management view (DMV). It opens in its own tab, so you can read, copy or adapt the SQL.

**Prerequisites**

- A connection to SQL Server or Azure SQL Database. The SQLite sample offers only **Object Explorer Details**.
- The permissions listed for each report. Without them, a report can return fewer rows, no rows or an error.

![An Explorer report open in its own tab, with its SQL above the results](/screenshots/en/reports.png)

## Open a report

1. Expand the active database in Object Explorer.
2. Open the folder that holds the report, for example **Query Store**.
3. Click the report name, for example **Top queries by duration**.

SQL Studio opens a tab named after the report, writes its SQL in the editor and runs it. Two reports also have toolbar icons and a **View** menu entry: **Object Explorer Details** and **Activity Monitor**.

Reports are snapshots. To see newer data, click the report again (it opens a fresh tab) or press **F5** in its tab.

::: info How reports run
A report runs as soon as you open it, on the connection's single session, while the connection is idle. Opening it is not an editor run, so it is not recorded in the [query history](/run/history). Pressing **F5** in a report tab is an ordinary editor run: it is recorded and goes through the [Production guard](/run/production) like any script.
:::

## Where to find each report

| Report | Location |
| --- | --- |
| **Object Explorer Details** | Toolbar icon, **View** menu |
| **Activity Monitor** | Toolbar icon, **View** menu |
| **Saved diagrams**, **Foreign keys** | **Database Diagrams** folder |
| **External data sources**, **External tables** | **External Resources** folder |
| **User-defined types** | **Programmability → Types** |
| **Query Store options**, **Top queries by duration** | **Query Store** folder |
| **Event sessions** | **Extended Events** folder |
| **Recent ring buffer events**, **Live session targets** | **XEvent Profiler** folder |
| **Database files**, **Partition schemes** | **Storage** folder |
| **Users**, **Roles**, **Schemas**, **Permissions** | **Security** folder |

## Permissions at a glance

SQL Server applies two kinds of rules:

- **Catalog views** such as `sys.objects` and `sys.foreign_keys` show only the objects you own or have some permission on. Microsoft calls this [metadata visibility](https://learn.microsoft.com/sql/relational-databases/security/metadata-visibility-configuration). A report over a catalog view therefore succeeds for everyone but can list fewer rows.
- **DMVs** need state permissions. Per Microsoft's documentation, a server-scoped DMV needs `VIEW SERVER STATE` up to SQL Server 2019 and `VIEW SERVER PERFORMANCE STATE` from SQL Server 2022, and a database-scoped one needs `VIEW DATABASE STATE` or, from SQL Server 2022, `VIEW DATABASE PERFORMANCE STATE`.

| Report | Reads | Permission per Microsoft's documentation |
| --- | --- | --- |
| **Object Explorer Details** | `sys.objects` | Metadata visibility |
| **Activity Monitor** | `sys.dm_exec_requests` | `VIEW SERVER STATE` (2019 and earlier) or `VIEW SERVER PERFORMANCE STATE` (2022 and later) to see other sessions |
| **Saved diagrams** | `dbo.sysdiagrams` | `SELECT` on `dbo.sysdiagrams` |
| **Foreign keys** | `sys.foreign_keys` | Metadata visibility |
| **External data sources** | `sys.external_data_sources` | Metadata visibility |
| **External tables** | `sys.external_tables` | Metadata visibility |
| **User-defined types** | `sys.types` | Metadata visibility |
| **Query Store options** | `sys.database_query_store_options` | `VIEW DATABASE STATE`, or `VIEW DATABASE PERFORMANCE STATE` (2022 and later) |
| **Top queries by duration** | `sys.query_store_*` views | `VIEW DATABASE STATE`, or `VIEW DATABASE PERFORMANCE STATE` (2022 and later) |
| **Event sessions** | `sys.server_event_sessions` (SQL Server), `sys.database_event_sessions` (Azure SQL Database) | `VIEW SERVER STATE` (2019 and earlier) or `VIEW SERVER PERFORMANCE STATE` (2022 and later); on Azure SQL Database, `VIEW DATABASE PERFORMANCE STATE` |
| **Recent ring buffer events**, **Live session targets** | `sys.dm_xe_sessions` and `sys.dm_xe_session_targets`, or the `sys.dm_xe_database_*` views on Azure SQL Database | `VIEW SERVER STATE` / `VIEW SERVER PERFORMANCE STATE`; on Azure SQL Database, `VIEW DATABASE PERFORMANCE STATE` |
| **Database files** | `sys.database_files` | Membership in `public` |
| **Partition schemes** | `sys.partition_schemes` | Metadata visibility |
| **Users**, **Roles** | `sys.database_principals` | You see yourself, fixed roles and the principals you have permission on |
| **Schemas** | `sys.schemas` | Metadata visibility |
| **Permissions** | `sys.database_permissions` | You see your own permissions; others need `VIEW DEFINITION`, `ALTER ANY USER` or a permission on the user |

To grant a reader the database state permission, for example:

```sql
GRANT VIEW DATABASE STATE TO [report_reader];
```

## Object details and activity

### Object Explorer Details

Lists up to 1,000 user objects of the active database, ordered by schema and name, with `schema`, `name`, `type_desc`, `create_date` and `modify_date`.

```sql
SELECT TOP (1000) SCHEMA_NAME(schema_id) AS [schema], name, type_desc, create_date, modify_date
FROM sys.objects WHERE is_ms_shipped=0 ORDER BY 1,2;
```

Use it to answer "what changed recently?". Sort the loaded rows by clicking the `modify_date` header twice. See [Sort, filter and summarize](/run/results).

On the SQLite sample, this report lists the sample's tables and views with their stored `sql`.

### Activity Monitor

::: tip A monitor that refreshes itself
For sessions that refresh every few seconds, sleeping sessions that hold transactions and blocking chains drawn as a tree, use **Connection → Live Activity Monitor** (**Ctrl+Shift+A**). See [Live Activity Monitor](/explore/activity-monitor).
:::

Lists up to 1,000 requests running on the server, except the one SQL Studio uses to ask, ordered by elapsed time:

| Column | Meaning |
| --- | --- |
| `session_id` | The session running the request. |
| `database` | The database it runs in. |
| `status`, `command` | What it is doing, for example `running` and `SELECT`. |
| `blocking_session_id` | The session that blocks it, or 0. |
| `wait_type`, `wait_time` | What it waits for, and for how long in milliseconds. |
| `cpu_time`, `total_elapsed_time` | CPU and elapsed time in milliseconds. |
| `reads`, `writes` | Reads and writes so far. |

A row with a non-zero `blocking_session_id` is waiting for another session. Without the server state permission you see only your own session, which the report excludes, so the report is empty.

::: info Azure SQL Database
Microsoft documents that `VIEW SERVER STATE` cannot be granted in Azure SQL Database and that `sys.dm_exec_requests` is limited to your own connection there. Expect an empty **Activity Monitor** on Azure SQL Database.
:::

**Activity Monitor** is not available on the SQLite sample.

## Diagrams and foreign keys

### Saved diagrams

Lists up to 1,000 database diagrams saved by SQL Server Management Studio, with `diagram_id`, `name`, `principal_id` and `version`. If `dbo.sysdiagrams` does not exist or you cannot see it, the report returns a single row: **No visible diagrams**. SQL Studio lists diagrams. It does not draw them.

### Foreign keys

Lists up to 1,000 foreign keys with the `schema` and `table` that own them, the key `name` and the `referenced_table`.

```sql
SELECT TOP (1000) OBJECT_SCHEMA_NAME(parent_object_id) AS [schema], OBJECT_NAME(parent_object_id) AS [table], name, OBJECT_NAME(referenced_object_id) AS referenced_table
FROM sys.foreign_keys ORDER BY 1,2,3;
```

This is the quickest way to see how tables relate before you write a join. For the key columns, adapt it:

```sql
SELECT f.name AS foreign_key,
       OBJECT_SCHEMA_NAME(k.parent_object_id) + N'.' + OBJECT_NAME(k.parent_object_id) AS child_table,
       pc.name AS child_column,
       OBJECT_SCHEMA_NAME(k.referenced_object_id) + N'.' + OBJECT_NAME(k.referenced_object_id) AS parent_table,
       rc.name AS parent_column
FROM sys.foreign_key_columns AS k
JOIN sys.foreign_keys AS f ON f.object_id = k.constraint_object_id
JOIN sys.columns AS pc ON pc.object_id = k.parent_object_id AND pc.column_id = k.parent_column_id
JOIN sys.columns AS rc ON rc.object_id = k.referenced_object_id AND rc.column_id = k.referenced_column_id
ORDER BY child_table, foreign_key, k.constraint_column_id;
```

## Programmability and external resources

| Report | Columns | Up to |
| --- | --- | --- |
| **User-defined types** | `schema`, `name`, `max_length`, `is_table_type` | 1,000 rows |
| **External data sources** | `name`, `type_desc`, `location` | 1,000 rows |
| **External tables** | `schema`, `name`, `location` | 1,000 rows |

The external reports return rows only on servers and databases that use external data sources or external tables, such as PolyBase or data virtualization.

## Query Store

Query Store keeps a history of queries, plans and runtime statistics inside each database. It is on by default in Azure SQL Database. On SQL Server, a database owner can turn it on:

```sql
ALTER DATABASE CURRENT SET QUERY_STORE = ON;
```

### Query Store options

Returns every column of `sys.database_query_store_options`, including `actual_state_desc` (for example `READ_WRITE` or `OFF`), the capture mode and the storage size. Check this report first when **Top queries by duration** is empty.

### Top queries by duration

Lists the 50 slowest entries by average duration, with `query_id`, `last_execution_time`, `count_executions`, `average_ms` and `query_sql_text`.

```sql
SELECT TOP (50) q.query_id, s.last_execution_time, s.count_executions, s.avg_duration / 1000.0 AS average_ms, t.query_sql_text
FROM sys.query_store_runtime_stats s JOIN sys.query_store_plan p ON s.plan_id=p.plan_id
JOIN sys.query_store_query q ON p.query_id=q.query_id JOIN sys.query_store_query_text t ON q.query_text_id=t.query_text_id
ORDER BY s.avg_duration DESC;
```

Query Store records runtime statistics per plan and per time interval, so the same `query_id` can appear on several rows. To tune one of these queries, copy its text into a tab and look at its [execution plan](/performance/plans).

## Extended Events

### Event sessions

Lists up to 1,000 Extended Events sessions defined on the server (`sys.server_event_sessions`), or, on Azure SQL Database, the database-scoped sessions (`sys.database_event_sessions`), with every column of that view.

### Recent ring buffer events

Reads up to 100 recent events from the `ring_buffer` targets of the sessions that are running, newest first: the session `name`, `utc_time`, `event_name` and `details` (the event as XML). Only running sessions with a `ring_buffer` target have events here. On SQL Server, the built-in `system_health` session usually has one.

### Live session targets

Lists up to 100 targets of running sessions with `name`, `target_name`, `execution_count` and `target_data`.

### Try it with your own session

On a test server where you hold `ALTER ANY EVENT SESSION`, create a small session, run a few queries and open **Recent ring buffer events**:

```sql
CREATE EVENT SESSION [StudioDemo] ON SERVER
ADD EVENT sqlserver.sql_batch_completed
ADD TARGET package0.ring_buffer;

ALTER EVENT SESSION [StudioDemo] ON SERVER STATE = START;
```

Clean up when you finish:

```sql
ALTER EVENT SESSION [StudioDemo] ON SERVER STATE = STOP;
DROP EVENT SESSION [StudioDemo] ON SERVER;
```

On Azure SQL Database, use `ON DATABASE` instead of `ON SERVER`.

::: warning Event data can be sensitive
Events can include query text and values. Treat the results like the data they describe.
:::

## Storage

| Report | Columns |
| --- | --- |
| **Database files** | `name`, `type_desc` (`ROWS` or `LOG`), `state_desc` and `size_mb` (the file size in megabytes) |
| **Partition schemes** | `name`, `data_space_id`, `function_id` |

## Security

| Report | Columns |
| --- | --- |
| **Users** | `name`, `type_desc` and `default_schema_name` of SQL users, Windows users and groups, and external (Microsoft Entra) users and groups |
| **Roles** | `name` and `is_fixed_role` of database roles |
| **Schemas** | `name` and `owner_name` |
| **Permissions** | `grantee`, `class_desc`, `state_desc` (for example `GRANT` or `DENY`) and `permission_name` |

Each security report returns up to 1,000 rows. To check what you can do yourself, compare **Permissions** with a direct question to the server:

```sql
SELECT permission_name
FROM fn_my_permissions(NULL, 'DATABASE')
ORDER BY permission_name;
```

## Troubleshooting

| Problem | Likely cause |
| --- | --- |
| `VIEW SERVER STATE permission was denied` or a similar error | The report reads a DMV. Ask for the state permission listed above. |
| **Activity Monitor** is empty | Only your own request is running, you lack the server state permission, or you are on Azure SQL Database. |
| **Top queries by duration** is empty | Query Store is off or has no data yet. Check **Query Store options**. |
| **Recent ring buffer events** is empty | No running session has a `ring_buffer` target, or the server state permission is missing. |
| A security report shows only your user | You do not have permission to see other principals. |
| A report is greyed out or does nothing | The connection is busy. Wait, or press **Esc**. |

## Next steps

- [Script objects](/explore/scripting) you found in a report.
- Read [execution plans](/performance/plans) for a slow query from Query Store.
- Measure a query with [I/O and time statistics](/performance/statistics).
