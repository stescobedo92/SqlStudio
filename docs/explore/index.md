---
title: Object Explorer
description: Browse servers, databases and objects, preview rows, load columns, keys and indexes, filter names and refresh the catalog in SQL Studio's Object Explorer.
---

# Object Explorer

Object Explorer is the tree on the left of the window. It lists your saved connections, the databases on each server and the objects in the active database. From it you can preview rows with one click, inspect columns, keys and indexes, open read-only properties, generate scripts and run catalog reports.

This page goes from the basics (expanding a server and previewing a table) to the details of each action.

**Prerequisites**

- SQL Studio is installed and running. See [Install](/guide/install).
- At least one connection is open. The built-in **Local sample (SQLite)** is enough to follow most steps. See [Connect to a server](/connect/).

![Object Explorer with a connected server, its databases and the folders of the active database](/screenshots/en/explorer-connections.png)

## The parts of Object Explorer

| Part | What it does |
| --- | --- |
| Header | Shows **Object Explorer**, or **Filter ·** followed by your filter text while a filter is active. The button on the right hides the pane. **F8** does the same. |
| **Connect** | Opens the connection form. |
| Toolbar icons | **Disconnect**, **Cancel execution**, **Filter objects**, **Refresh catalog**, **Object Explorer Details**, **Activity Monitor** and **New Database** (or **New Database Azure**). Hover over an icon to read its name in the status bar. When the pane is narrow, the icons that do not fit are hidden. |
| Tree | Servers, the **Databases** folder, databases and object folders. |

The colour of a server icon tells you its state: green when the session is open, gold while it connects and grey when it is disconnected. A server tagged **Development**, **Test** or **Production** shows a coloured badge at the end of its row, and a lock icon appears there while that session has an open transaction. See [Environment tags](/connect/environments) and [Transactions](/run/transactions).

::: tip Resize the pane
Drag the divider between Object Explorer and the editor to make the tree wider or narrower. **View → Object Explorer** (**F8**) hides and shows it.
:::

## Expand a server and its databases

1. Click a server to select and expand it. Click the selected server again to collapse it. A **double-click** on a disconnected server reconnects it.
2. Expand **Databases**. SQL Studio lists the databases that are online and that your login can access.
3. Click a database to make it the active database of the connection. SQL Studio switches the session to it and loads its catalog. The active database is the one that shows its folders.

All the tabs of a connection share one session, so they also share the active database. The database selector in the toolbar shows the same value. See [The interface](/guide/interface).

::: info Azure SQL Database
On Azure SQL Database a session cannot switch databases with `USE`, so the **Databases** folder lists only the database you connected to. To work in another one, open the database selector in the toolbar and choose **Open another database…**, which opens a new connection form with the same server and sign-in. See [Azure SQL and Entra ID](/connect/azure).
:::

### The folders of a database

Under the active database, SQL Studio groups the user objects (objects that SQL Server did not ship) in folders. A folder that holds objects shows their count in parentheses, for example **Tables (12)**.

| Folder | Contents |
| --- | --- |
| **Database Diagrams** | The **Saved diagrams** and **Foreign keys** reports. |
| **Tables** | User tables. |
| **Views** | User views. |
| **External Resources** | The **External data sources** and **External tables** reports. |
| **Synonyms** | Synonyms. |
| **Programmability** | **Stored procedures**, **Functions**, **Sequences**, **Triggers** and **Types** (with the **User-defined types** report). |
| **Query Store** | The **Query Store options** and **Top queries by duration** reports. |
| **Extended Events** | The **Event sessions** report. |
| **XEvent Profiler** | The **Recent ring buffer events** and **Live session targets** reports. |
| **Storage** | The **Database files** and **Partition schemes** reports. |
| **Security** | The **Users**, **Roles**, **Schemas** and **Permissions** reports. |

Each object appears as `schema.name`. The reports are described in [Explorer reports](/explore/reports).

::: info The SQLite sample
The local sample shows only **Tables** and **Views**, because SQLite has no schemas, procedures or server catalog. Its single schema is `main`.
:::

## Preview rows with one click

Click a table or view name. SQL Studio opens a tab named after the object, writes a `SELECT` for it and runs it right away. The results pane opens with the rows.

```sql
SELECT TOP (100) *
FROM [dbo].[Customers];
```

On the SQLite sample the same click writes `SELECT * … LIMIT 100;` instead.

1. Choose how many rows a preview loads in **Query**: **Preview 20 rows**, **Preview 100 rows** (the default) or **Preview 1,000 rows**. The choice is saved and applies to the next preview.
2. Click the same object again to refresh its preview. SQL Studio reuses the object's tab instead of opening a new one.
3. Edit the generated SQL if you want, then press **F5**. Your edited tab stays yours: SQL Studio keeps it and runs your text only when you ask.

Only the generated `SELECT` runs automatically. SQL Studio never runs a selection or a script of yours as part of a preview.

::: tip When the connection is busy
A connection runs one operation at a time. If you click an object while a query runs, SQL Studio waits and then loads the last object you clicked. A new click can cancel an earlier automatic preview that is still loading, but it never cancels a script you started yourself.
:::

### What other objects do on a click

| You click | SQL Studio |
| --- | --- |
| A table or view | Opens and runs a preview, as above. |
| A stored procedure | Opens a tab with `-- Review parameters before executing` and an `EXEC` line for the procedure. Nothing runs until you press **F5**. |
| A function, synonym, sequence or trigger | Opens its **Properties**. |
| A report | Opens the report in a new tab and runs it. See [Explorer reports](/explore/reports). |

For a procedure, add the parameters it needs before you run it:

```sql
-- Review parameters before executing
EXEC [dbo].[GetCustomerOrders] @CustomerId = 42;
```

## Load columns, keys and indexes

Tables and views have an arrow to the left of their name. Click the arrow, not the name, to load the object's members below it without running a preview. The status bar names the arrow **Columns, keys and indexes**.

- Columns come first, in their table order, as `name · data type`. Primary key columns have a lock icon.
- Indexes and constraints follow as `name · type`, for example `PK_Customers · CLUSTERED`.

Click the arrow again to collapse the list. Only one object is expanded at a time. Clicking a member opens the object's **Properties**.

The lookup is a read-only metadata query with fixed SQL. On SQL Server it reads `sys.columns`, `sys.indexes` and `sys.objects`. On the sample it reads `pragma_table_xinfo`.

## Right-click an object

Right-click a table or view to open its menu:

| Item | What it does |
| --- | --- |
| **Preview data** | The same preview as a click on its name. |
| **Script Table as** / **Script View as** | Generates a script for review. See [Script objects](/explore/scripting). |
| **Properties** | Opens a read-only metadata query. |

Other objects (procedures, functions and so on) offer **Properties** only.

![The context menu of a table in Object Explorer](/screenshots/en/object-menu.png)

### Properties

**Properties** opens a new tab named after the object, with a metadata query that SQL Studio runs right away. The query only reads catalog views, so you can run it again with **F5** or copy it.

For a table or view, the query returns three result sets. Use the arrows beside **Results** to move between them:

1. The columns: `column_id`, `name`, `data_type`, `max_length`, `precision`, `scale`, `is_nullable`, `is_identity` and `is_computed`.
2. The indexes: `name`, `type_desc`, `is_unique` and `is_primary_key`.
3. The objects that belong to it, such as constraints and triggers: `name` and `type_desc`.

This is the query for a table named `dbo.Orders`:

```sql
DECLARE @id int = OBJECT_ID(N'[dbo].[Orders]');
SELECT column_id, name, TYPE_NAME(user_type_id) AS data_type, max_length, precision, scale,
       is_nullable, is_identity, is_computed
FROM sys.columns WHERE object_id = @id ORDER BY column_id;
SELECT name, type_desc, is_unique, is_primary_key FROM sys.indexes WHERE object_id = @id;
SELECT name, type_desc FROM sys.objects WHERE parent_object_id = @id;
```

For a procedure, function, synonym, sequence or trigger, **Properties** returns one row with `name`, `type_desc`, `create_date`, `modify_date` and `definition`:

```sql
SELECT name, type_desc, create_date, modify_date, OBJECT_DEFINITION(object_id) AS definition
FROM sys.objects WHERE object_id = OBJECT_ID(N'[dbo].[GetCustomerOrders]');
```

::: info Why a definition can be NULL
SQL Server returns a module's source only to users who can see it, for example with `VIEW DEFINITION` on the object. Without that permission, or for an encrypted module, `definition` is `NULL`.
:::

On the sample, **Properties** runs `SELECT * FROM pragma_table_xinfo('Orders');`.

## Filter object names

A large database can hold thousands of objects. Filter the tree to find the ones you need.

1. Click the funnel icon (**Filter objects**) in the Object Explorer toolbar, or right-click the server, **Databases** or a database and choose **Filter objects…**.
2. Type part of a name in **Schema or name contains** and choose **Apply**.
3. SQL Studio keeps the objects whose `schema.name` contains your text, ignoring case, and opens every folder that has a match. The header shows **Filter ·** and your text, and the funnel turns blue.

| Filter | Matches |
| --- | --- |
| `order` | `dbo.Orders`, `sales.OrderLines`, `dbo.usp_ReorderStock` |
| `sales.` | Every object in the `sales` schema |
| `dbo.cust` | `dbo.Customers`, `dbo.CustomerNotes` |

To remove the filter, right-click and choose **Clear filter**, or apply an empty filter ("Leave blank to show all objects"). The folders return to the state they had before you filtered.

::: tip Filtering happens on this computer
The filter works on the catalog SQL Studio already loaded. It sends nothing to the server.
:::

## Refresh the catalog

SQL Studio loads the catalog when a connection opens and when you switch databases. It does not notice objects that a script or another user creates or drops later. Refresh it after schema changes:

- **Connection → Refresh catalog**,
- the **Refresh catalog** icon in the Object Explorer toolbar, or
- right-click the server or a database and choose **Refresh**.

The refresh reloads the database list and the object list of the active database. It also collapses any expanded columns and forgets the column lists that [autocompletion](/editor/autocomplete) loaded, so they are read again when needed.

```sql
CREATE TABLE dbo.Invoices (
    InvoiceId int IDENTITY(1, 1) PRIMARY KEY,
    CustomerId int NOT NULL,
    Total decimal(12, 2) NOT NULL
);
-- Then: Connection → Refresh catalog. dbo.Invoices appears under Tables.
```

## Right-click a server or database

| Item | Where | What it does |
| --- | --- | --- |
| **New Query** | Server, **Databases**, database | Opens a blank editor. On a database other than the active one, SQL Studio switches first and opens the tab only when the switch succeeds. |
| **New Database** / **New Database Azure** | Server, **Databases**, database | Creates a database. See [Create databases](/explore/databases). |
| **Refresh** | Connected server or database | Refreshes the catalog. |
| **Filter objects…** / **Clear filter** | Connected server or database | Filters the tree, or removes the filter. |
| **Disconnect** / **Connect** | Server | Ends or reopens the session. The profile and the tabs stay. |
| **Environment** | Server | Tags the connection **Development**, **Test** or **Production**. |
| **Delete connection…** | Server | Removes the local profile, its saved SQL password and its tabs, after confirmation. |

See [Saved connections](/connect/saved-connections) for **Disconnect** and **Delete connection…**.

## Troubleshooting

| Problem | What to check |
| --- | --- |
| A table you just created is missing | Run **Connection → Refresh catalog**. |
| A database is missing from **Databases** | SQL Studio lists databases that are online and that your login can access. On Azure SQL Database, only the connected database appears; use **Open another database…**. |
| Objects you expect are missing | Catalog views show only objects you own or have some permission on. Ask for the permission you need, such as `VIEW DEFINITION`. |
| A click does nothing | The connection may be busy. Wait for the running query, or press **Esc** to cancel it. |
| The toolbar icons are missing | The pane is too narrow. Drag the divider to widen it. |
| **Activity Monitor** and **New Database** are greyed out | They are not available on the SQLite sample, and they wait while the connection is busy. |

## Next steps

- [Script objects](/explore/scripting) as `CREATE`, `ALTER`, `SELECT` or DML templates.
- Read the [Explorer reports](/explore/reports) and the permissions they need.
- [Create databases](/explore/databases) on SQL Server and Azure SQL.
- Learn to read [result sets and messages](/run/results).
