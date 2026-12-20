---
title: Menus
description: Every menu in SQL Studio, from the menu bar (File, Edit, View, Query, Git, Connection, Help) to the toolbar, the Object Explorer context menus, the scripting submenus and the AI chat pickers, with what each item does.
---

# Menus

This page lists every menu item in the order SQL Studio shows it. Some items that do not apply right now stay visible in gray, for example **Refresh catalog** while disconnected; others appear only when they apply, as noted below. Items with a **›** open a submenu, and a check mark shows the current choice of an option.

![SQL Studio with the menu bar, toolbar, Object Explorer, editor and results](/screenshots/en/overview.png)

The menu bar has seven menus: **File**, **Edit**, **View**, **Query**, **Git**, **Connection** and **Help**. In a narrow window, the menus that do not fit are hidden from the right.

## File

| Item | Shortcut | What it does |
| --- | --- | --- |
| **New query** | Ctrl+N | Opens an empty tab on the current connection. |
| **Open SQL file…** | Ctrl+O | Opens a UTF-8 file of up to 4 MiB in a new tab. A byte-order mark is removed. |
| **Save as…** | Ctrl+S | Saves the editor text to a file and names the tab after it. With a Git repository open, the dialog starts in its folder. |
| **Close tab** | Ctrl+W | Closes the current tab, asking first if it has unsaved changes (**Close query** → **Discard**). The last tab of a connection is replaced by an empty one. |
| **Exit** | Alt+F4, none on macOS | Quits. SQL Studio asks first when tabs have unsaved changes, an operation is running, chat or query history changes are not saved yet, or a connection has an open transaction (**Roll back and exit**). |

## Edit

| Item | Shortcut | What it does |
| --- | --- | --- |
| **Undo** | Ctrl+Z | Undoes the last edit. A format, a **Replace all** or a comment toggle is one step. |
| **Redo** | Ctrl+Y | Redoes the last undone edit. **Ctrl+Shift+Z** works too. |
| **Cut** / **Copy** / **Paste** | Ctrl+X / Ctrl+C / Ctrl+V | Clipboard actions on the focused text or, for **Copy**, the selected grid cells. |
| **Select all** | Ctrl+A | Selects the whole script. |
| **Find…** | Ctrl+F | Opens the find bar. |
| **Replace…** | Ctrl+H | Opens the find bar with a **Replace** field. |
| **Go to line…** | Ctrl+G | Moves the cursor to a line. |
| **Toggle line comment** | Ctrl+/ | Adds or removes `-- ` on the current or selected lines. |
| **Format SQL** | Ctrl+Shift+F | Lays out the selection or the whole script with the T-SQL parser. Never runs it. |
| **Insert snippet…** | Ctrl+J | Opens the snippet picker. Choosing a snippet inserts its text at the caret and never runs it. See [Snippets](/editor/snippets). |
| **Ask AI to edit…** | Ctrl+K | Opens a prompt at the selection, or at the batch around the caret, that shows exactly what would go to the tab's AI provider. **Enter** sends, and the proposal comes back as a diff to accept or reject. Never runs anything. See [Ask AI to edit](/editor/ask-ai). |
| **Save selection as snippet…** | | Saves the selected SQL as one of your snippets, with a title and a prefix. Gray while nothing is selected. |

## View

| Item | Shortcut | What it does |
| --- | --- | --- |
| **Command palette…** | Ctrl+Shift+P | Opens one search over the menu commands, the tabs, the query history and the objects of the active database. See [Command palette](/editor/palette). |
| **AI chat** | | Shows or hides the AI chat panel on the right. Checked while open. |
| **Git repository** | | Shows or hides the Git panel on the right. Checked while open. |
| **Object Explorer Details** | | Opens a report of the database's objects in a new tab. |
| **Activity Monitor** | | Opens a report of the server's running requests. Not available on the SQLite sample. For a view that refreshes by itself, use **Connection → Live Activity Monitor**. |
| **Object Explorer** | F8 | Shows or hides the tree on the left. |
| **Results pane** | Ctrl+R | Shows or hides the pane under the editor. |
| **Results** | | Shows the grid of the current result set. |
| **JSON** | | Shows the current result set as JSON. |
| **Messages** | | Shows server messages, errors and the run status. |
| **Plan** | | Shows the **Plan** tab. |
| **Chart** | | Shows the current result set as a chart. See [Chart results](/run/charts). |
| **Problems** | Ctrl+Shift+M | Shows the [T-SQL analysis](/editor/analysis) findings of the tab, with a switch per rule. Again returns to the results. |
| **Light theme** / **Dark theme** | | Switches the theme. Remembered between launches. |
| **English** / **Español** | | Switches the interface language. SQL text, results and object names stay as they are. |

## Query

| Item | Shortcut | What it does |
| --- | --- | --- |
| **Execute** | F5 | Runs the selection, or the whole script. **Ctrl+Enter** works too. |
| **Cancel execution** | Esc | Requests cancellation. A second **Esc** while cancelling closes the session. |
| **Display estimated plan** | Ctrl+L | Asks SQL Server for the plan of the selection or the whole script without running it. |
| **Include actual plan** | Ctrl+M | Toggles, for this tab, whether runs return their actual plans. Checked while on. |
| **Pin plan as baseline** | | Keeps this tab's plan in memory as the baseline, like **Pin as baseline** in the **Plan** tab. Available while the tab has a plan. See [Compare plans](/performance/compare-plans). |
| **Compare plan with baseline** | | Compares this tab's plan with the baseline. Runs nothing. Available once a baseline is pinned. |
| **Clear plan baseline** | | Forgets the baseline. |
| **I/O and time statistics** | | Toggles, for this tab, `SET STATISTICS IO, TIME` around each run. Reports appear in **Messages**. |
| **Limit simple SELECT \*** | | When checked (the default), a standalone SQL Server `SELECT * FROM schema.object` fetches at most 1,001 rows. |
| **Copy results** | | Copies the current table, the JSON or the messages, as shown. |
| **Export to CSV…** | | Saves the loaded rows of the current result set as `Results.csv`. |
| **Edit rows** / **Stop editing rows** | F2 in the grid | Starts [editing](/run/edit-data) the current result set, or ends it. Gray unless the result comes from one table with a key. |
| **Apply grid changes** | Ctrl+Shift+Enter | Applies the pending grid changes in one transaction. Gray while nothing waits. |
| **Export all rows…** | Ctrl+Shift+E | Asks for a format (CSV, Excel workbook or JSON) and a file, then runs the selection or the whole script and writes every row of every result set. See [Export all rows](/run/export). |
| **History…** | Ctrl+Shift+H | Opens the query history. |
| **Save query history** | | When checked (the default), editor runs are recorded in the encrypted history. |
| **Preview 20 rows** / **Preview 100 rows** / **Preview 1,000 rows** | | How many rows a click on a table or view previews. 100 by default. |

## Git

| Item | What it does |
| --- | --- |
| **Select Repository…** | Opens a folder that contains a Git repository. |
| **Clone Repository…** | Clones an HTTPS URL into a subfolder of a folder you choose. |
| **Create Git Repository…** | Runs `git init` in a folder you choose. |
| **SQL files** | Shows or hides the Git panel with the repository's `.sql` files. |
| **Connect remote…** | Adds an HTTPS remote named `origin`. |
| **Refresh status** | Reads the branch and file status again. |
| **Commit current script…** | Commits the saved file of the current tab, alone. |
| **Pull (fast-forward)…** | Runs `git pull --ff-only` after confirmation. |
| **Push…** | Pushes the current branch to `origin` after confirmation. |
| **Close repository** | Closes the repository in SQL Studio. The folder is not changed. |

The last five items are available only while a repository is open and no Git operation is running. See [Work with Git](/git).

## Connection

| Item | What it does |
| --- | --- |
| **Connect to SQL Server…** | Opens the connect dialog. |
| **Refresh catalog** | Reloads databases and objects for the current connection. Use it after schema changes. |
| **Disconnect** / **Reconnect** | **Disconnect** ends the session and keeps the profile and tabs. While disconnected, the item reads **Reconnect**. |
| **Delete connection…** | Asks for confirmation, then removes the saved profile, its saved SQL password and its tabs. The server is not touched. |
| **Compare schemas…** | Compares two SQL Server databases or schemas and opens a sync script in a new tab, without running it. See [Compare schemas](/explore/schema-compare). |
| **Live Activity Monitor** | **Ctrl+Shift+A**. Opens a tab that refreshes the server's sessions, blocking chains and top queries. Not available on the SQLite sample. See [Live Activity Monitor](/explore/activity-monitor). |
| **Open local sample** | Opens the **Local sample (SQLite)** connection, adding it back if you deleted it. |

## Help

| Item | What it does |
| --- | --- |
| **About SQL Studio** | Shows the version and a short description. |

## Toolbar

From left to right:

| Control | What it does |
| --- | --- |
| **Connect** | Opens the connect dialog. |
| **New query** | Opens a new tab. |
| Open (folder icon) | **Open SQL file…** |
| Save (disk icon) | **Save as…** |
| Database selector | Lists the databases of the connection, with **Active** beside the current one. Choosing one switches the session's database for every tab of the connection. On Azure SQL Database, the list ends with **Open another database…**. |
| **Execute** (F5) | Runs the selection or the script. |
| Stop (square icon) | **Cancel execution**, while something runs. |
| Panel icons | Show or hide Object Explorer and the results pane. |
| **AI Chat** | Shows or hides the AI chat panel. |
| Server · sign-in method | The current connection, for example **Local sample · SQLite**, with a green dot when connected. |

In a narrow window, the toolbar shows icons without their labels and hides the controls that do not fit.

## Status bar

| Area | What it shows or does |
| --- | --- |
| Environment badge | **DEVELOPMENT**, **TEST** or **PRODUCTION** for a tagged connection. |
| **Open transaction** badge | Shown while the session has an open transaction. Click it to commit or roll back. |
| Status text | The last result, such as **Query executed successfully**, or a hint for the control under the mouse. |
| **Select Repository** / `folder · branch` | Opens the Git panel. |
| **Ln.** / **Col.** | The cursor position. |
| Time | The duration of the last operation, in milliseconds. |
| Rows | The loaded rows of the current result set, with **(limit)** when it was truncated. |

## Tab bar

| Control | What it does |
| --- | --- |
| A tab | Switches to it. Its icon tells a table preview, a view preview and a script apart. |
| **×** on a tab | **Close tab**. |
| **+** | **New query**. |
| Down arrow at the right | Lists all tabs of the connection when they do not fit. |

## Object Explorer toolbar

The header of Object Explorer reads **Object Explorer**, or **Filter · *text*** while a filter is active. Its icon at the right hides the tree, like **F8**. Under it, a row of buttons acts on the current connection:

| Button | What it does |
| --- | --- |
| **Connect** | Opens the connect dialog. In a narrow tree, only its icon shows. |
| Disconnect (unplugged icon) | **Disconnect** |
| Stop (square icon) | **Cancel execution**, while something runs |
| Filter (funnel icon) | **Filter objects…** It turns blue while a filter is active. |
| Refresh (circular arrows) | **Refresh catalog** |
| Details | **Object Explorer Details** report |
| Activity | **Activity Monitor** report. Not on the sample. |
| Database | **New Database** (or **New Database Azure**). Not on the sample. |

Hover over a button to read its name in the status bar. Buttons that do not fit the width of the tree are hidden.

## Object Explorer: server, Databases and database

Right-click a server row, the **Databases** folder or a database:

| Item | Where | What it does |
| --- | --- | --- |
| **New Query** | All three | Opens an empty tab. On a database other than the active one, SQL Studio first switches the session to it and opens the tab only if the switch succeeds. |
| **New Database** | All three, SQL Server | Opens **New Database** to create a database on the server. Not on the sample. |
| **New Database Azure** | All three, Azure SQL Database | The same, through a connection to `master`. It can incur charges. |
| **Refresh** | All three, when connected | Reloads the catalog. |
| **Filter objects…** | All three, when connected | Shows only objects whose schema or name contains a text. |
| **Clear filter** | When a filter is active | Shows all objects again. |
| **Disconnect** / **Connect** | Server and **Databases** | Ends or opens the session. |
| **Environment ›** | Server and **Databases** | **None**, **Development**, **Test** or **Production**. Not on the sample. |
| **Delete connection…** | Server and **Databases** | Removes the saved connection after confirmation. Shown in red. |

![The Environment submenu of a server](/screenshots/en/environment-menu.png)

A single click on a server selects it or expands its databases. A double-click on a disconnected server reconnects it.

## Object Explorer: tables, views and other objects

Right-click an object in the tree:

| Item | Objects | What it does |
| --- | --- | --- |
| **Preview data** | Tables and views | Opens a preview tab with `SELECT TOP (n) *` (`LIMIT n` on the sample) and runs it. |
| **Script Table as ›** / **Script View as ›** | Tables and views | Opens the scripting submenu. |
| **Properties** | All objects | Opens a read-only metadata query in a new tab. |

![The context menu of a table](/screenshots/en/object-menu.png)

Clicking a table or view name runs its preview; clicking a stored procedure opens `EXEC` with a reminder to review the parameters, without running it. Other objects open **Properties**. The arrow beside a table or view loads its columns, keys and indexes.

### Script Table as / Script View as

| Item | Generates |
| --- | --- |
| **SELECT TOP (1000)** | A `SELECT` of every column. On the sample: **SELECT LIMIT 1000**. |
| **CREATE** | The object's definition |
| **ALTER** | An `ALTER` template (not offered for views on the sample) |
| **DROP** | A `DROP` statement |
| **DROP AND CREATE** | A `DROP` followed by the definition |
| **INSERT** | An `INSERT` template with placeholders |
| **UPDATE** | An `UPDATE` template guarded by `WHERE 1 = 0` |
| **DELETE** | A `DELETE` template guarded by `WHERE 1 = 0` |

Each item opens a destination submenu:

| Destination | Result |
| --- | --- |
| **New Query Editor Window** | A new tab with the script |
| **Clipboard** | The script on the clipboard |
| **File…** | A save dialog |

![The Script Table as submenu with its destinations](/screenshots/en/script-as.png)

Nothing generated is executed. Review every script, replace the placeholders and check the conditions, especially the `WHERE 1 = 0` guard, before you run it. See [Script objects](/explore/scripting).

## Object Explorer folders with reports

Some folders of a connected SQL Server database contain report entries. Clicking one opens a read-only query in a new tab and runs it.

| Folder | Reports |
| --- | --- |
| **Database Diagrams** | **Saved diagrams**, **Foreign keys** |
| **External Resources** | **External data sources**, **External tables** |
| **Programmability → Types** | **User-defined types** |
| **Query Store** | **Query Store options**, **Top queries by duration** |
| **Extended Events** | **Event sessions** |
| **XEvent Profiler** | **Recent ring buffer events**, **Live session targets** |
| **Storage** | **Database files**, **Partition schemes** |
| **Security** | **Users**, **Roles**, **Schemas**, **Permissions** |

The sample shows only **Tables** and **Views**. See [Reports](/explore/reports).

## Chart tab

The bar above a chart has four menus. They only change the chart, which never queries the server again. See [Chart results](/run/charts).

| Menu | Items |
| --- | --- |
| Chart type | **Bar**, **Horizontal bar**, **Line**, **Area**, **Pie**, **Scatter** |
| **X** | Every column of the result set |
| **Y** | The numeric columns. Choosing one adds or removes it, and the menu stays open. Gray items would exceed the chart's series. |
| Aggregation | **No aggregation**, **Sum**, **Average**, **Count**, **Minimum**, **Maximum** |

**Copy chart data**, at the right of the tabs, copies the chart's points as a table.

## Compare schemas

| Control | What it does |
| --- | --- |
| **Source** / **Target** | A connection, a database and an optional schema for each side. The connection menu lists SQL Server connections, gray while disconnected. |
| **Compare** / **Cancel** | Reads both sides with fixed catalog queries, one connection at a time, or stops the read. **Enter** compares. |
| **Swap sides** | Exchanges the source and the target. |
| **Show identical objects** | Lists identical objects too. Off by default. |
| **Include drops and changes that lose data** | Writes drops and statements that can lose data as statements instead of comments. Off by default. |
| **Open sync script** | Opens the script in a new tab of the target connection. It never runs. |

See [Compare schemas](/explore/schema-compare).

## AI chat pickers

| Picker | Items |
| --- | --- |
| Provider | **ChatGPT**, **Claude**, **Ollama · local**, **OpenAI · API**, **Claude · API**. Changing the provider starts a new conversation in the tab. |
| Model | **Auto · plan default** for ChatGPT and Claude, a list of presets for the selected provider, and **Custom model…**, which opens **Settings** to type any model ID. |

The panel also has **History**, **+** (new chat), **Settings**, **Ask** / **Agent**, **Attach current tab** and **Send**. See [Set up the assistant](/ai/).
