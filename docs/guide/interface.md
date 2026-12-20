---
title: The interface
description: A tour of SQL Studio's menus, toolbar, Object Explorer, query tabs, editor, results pane and status bar, with themes, language and layout options.
---

# The interface

This page walks through the SQL Studio window from top to bottom. Each part links to the page that explains it in depth.

![The SQL Studio window: title bar and menus, toolbar, Object Explorer on the left, query tabs and editor in the middle, results pane below and the status bar at the bottom](/screenshots/en/overview.png)

| Area | Where | What it does |
| --- | --- | --- |
| Title bar and menus | Top | **File**, **Edit**, **View**, **Query**, **Git**, **Connection** and **Help** |
| Toolbar | Below the menus | Connect, new tab, open and save, database selector, **Execute**, cancel, layout toggles and **AI Chat** |
| Object Explorer | Left | Saved connections, their databases and objects |
| Query tabs and editor | Center | One or more scripts for the selected connection |
| Results pane | Below the editor | **Results**, **JSON**, **Messages** and **Plan** |
| Side panel | Right, when open | AI chat or the Git repository |
| Status bar | Bottom | Outcome of the last operation, environment and transaction badges, repository, caret position, time and row count |

## Menus

| Menu | Main items |
| --- | --- |
| **File** | **New query** (Ctrl+N), **Open SQL file…** (Ctrl+O), **Save as…** (Ctrl+S), **Close tab** (Ctrl+W), **Exit** |
| **Edit** | **Undo**, **Redo**, **Cut**, **Copy**, **Paste**, **Select all**, **Find…** (Ctrl+F), **Replace…** (Ctrl+H), **Go to line…** (Ctrl+G), **Toggle line comment** (Ctrl+/), **Format SQL** (Ctrl+Shift+F), **Insert snippet…** (Ctrl+J), **Save selection as snippet…** |
| **View** | **Command palette…** (Ctrl+Shift+P), **AI chat**, **Git repository**, **Object Explorer Details**, **Activity Monitor**, **Object Explorer** (F8), **Results pane** (Ctrl+R), **Results**, **JSON**, **Messages**, **Plan**, **Light theme**, **Dark theme**, **English**, **Español** |
| **Query** | **Execute** (F5), **Cancel execution** (Esc), **Display estimated plan** (Ctrl+L), **Include actual plan** (Ctrl+M), **I/O and time statistics**, **Limit simple SELECT \***, **Copy results**, **Export to CSV…**, **History…** (Ctrl+Shift+H), **Save query history**, **Preview 20 rows**, **Preview 100 rows**, **Preview 1,000 rows** |
| **Git** | **Select Repository…**, **Clone Repository…**, **Create Git Repository…**, **SQL files**, **Connect remote…**, **Refresh status**, **Commit current script…**, **Pull (fast-forward)…**, **Push…**, **Close repository** |
| **Connection** | **Connect to SQL Server…**, **Refresh catalog**, **Disconnect** or **Reconnect**, **Delete connection…**, **Open local sample** |
| **Help** | **About SQL Studio**, which shows the version |

A check mark beside an item means the option is on. Items that don't apply at the moment appear in gray. For every item, see the [menu reference](/reference/menus). To find a command without opening the menus, press **Ctrl+Shift+P** for the [command palette](/editor/palette).

::: tip macOS
On a Mac, **⌘** works wherever this guide says **Ctrl**, for example **⌘F** to find.
:::

## Toolbar

| Control | What it does |
| --- | --- |
| **Connect** | Opens the connection form. See [Connect to SQL Server](/connect/). |
| **New query** | Opens an empty tab on the selected connection (Ctrl+N). |
| Folder icon | Opens a UTF-8 SQL script up to 4 MiB in a new tab (Ctrl+O). |
| Disk icon | Saves the current script with a file dialog (Ctrl+S). |
| Database selector | Shows the active database. Open it to switch to another database on the same server. On Azure SQL Database it offers **Open another database…**. |
| **Execute F5** | Runs the selection, or the whole script. Gray while the connection is busy or closed. |
| Square icon | Cancels the running operation. Red while something runs. |
| Panel icons | Show or hide Object Explorer (F8) and the results pane (Ctrl+R). |
| **AI Chat** | Opens the assistant in the side panel. See [AI assistant](/ai/). |
| Connection label | The server and sign-in method of the selected connection, with a green dot while it is connected and a gray dot when it is not. |

When the window is narrow, the toolbar keeps the icons and hides some labels.

## Object Explorer

Object Explorer lists your saved connections. Under each connection you find **Databases**, and under each database, folders such as **Tables**, **Views**, **Programmability**, **Synonyms**, **Storage** and **Security**. The folder names show how many objects they hold, such as **Tables (3)**.

| Action | Result |
| --- | --- |
| Click a server | Selects its connection. The tabs and toolbar switch to it. |
| Double-click a disconnected server | Reconnects it. |
| Click a table or view | Previews its rows in a tab. |
| Click the arrow beside a table or view | Loads its columns, keys and indexes. |
| Right-click a server, **Databases** or a database | **New Query**, **New Database**, **Refresh**, **Filter objects…**. On a server or **Databases** also **Disconnect** or **Connect**, **Environment** and **Delete connection…** |
| Right-click a table or view | **Preview data**, **Script Table as** or **Script View as**, **Properties** |

The buttons at the top of the explorer are **Connect**, disconnect, cancel, filter, refresh, **Object Explorer Details**, **Activity Monitor** and new database. A server row shows its [environment tag](/connect/environments) as a colored pill and a lock while a [transaction is open](/run/transactions).

For everything the explorer can do, see [Explore databases](/explore/).

## Query tabs

Each connection has its own tabs. All tabs of a connection share one session, so they share the active database, temporary tables and any open transaction.

- **+** after the last tab opens a new one. The arrow at the right lists every tab when they don't all fit.
- An asterisk after the name, as in `Query2.sql *`, marks unsaved changes. Closing such a tab asks before discarding them.
- A table preview tab shows the object's name, such as `dbo.Orders`, with a table or view icon.
- On a connection tagged Development, Test or Production, a green, amber or red line runs under each tab.
- **Ctrl+Tab** moves to the next tab and **Ctrl+W** closes the current one.

## Editor

The editor shows line numbers, highlights the current line and colors keywords, functions, numbers, strings and comments. The find bar opens over its top right corner. See [Editing basics](/editor/).

## Results pane

| Tab | Shows |
| --- | --- |
| **Results** | The grid of the current result set, with a filter box, the loaded row count and a summary of selected cells. **Copy** and **CSV** are on the right. |
| **JSON** | The current result set as a JSON array, with **Copy JSON**. Appears once a query returned a grid. |
| **Messages** | Server messages, errors and the final status line. Offers **Go to line** for a SQL Server error. |
| **Plan** | Execution plans: estimated with Ctrl+L, actual with Ctrl+M. See [Execution plans](/performance/plans). |

With several result sets, arrows and a counter such as **2/3** appear next to the tabs. When columns don't fit, arrows near **Copy** move between them. See [Work with results](/run/results).

## Status bar

From left to right, the status bar shows:

| Item | Example |
| --- | --- |
| Status icon | A check mark, a clock while running, an X after an error or a square after a cancel |
| Environment badge | **PRODUCTION** in red, **TEST** in amber or **DEVELOPMENT** in green |
| Transaction badge | **Open transaction**, or **Open transactions (2)** for nested ones. Click it to commit or roll back. |
| Status text | **Ready**, **Executing query…**, **Query executed successfully** or a hint for the control under the mouse |
| Repository | **Select Repository**, or the folder and branch of the open Git repository |
| Caret | **Ln. 12    Col. 5** |
| Time | Duration of the last operation, such as **38 ms** |
| Rows | Rows in the current result set, such as **60 rows**, **1000 rows (limit)** or **16 rows…** while more load |

The bar turns red after an error. While you hover a button, it names what the button does.

## Themes and language

Open **View** and choose:

- **Light theme** or **Dark theme**.
- **English** or **Español**.

English and the light theme are the defaults. Both choices persist across launches. Switching languages keeps your SQL text, result data and database object names as they are.

![SQL Studio in the dark theme with the same query and results](/screenshots/en/overview-dark.png)

## Resize and hide panes

- Drag the divider between Object Explorer and the editor to change the explorer's width.
- Drag the divider between the editor and the results to change their heights.
- Drag the left edge of the side panel to change its width.
- Press **F8** to hide or show Object Explorer, and **Ctrl+R** to hide or show the results pane. The panel icons in the toolbar and the **View** menu do the same.

Running a query shows the results pane again if it was hidden. Pane sizes and visibility apply to the current session.

## Keyboard focus

Clicking the grid, the JSON view or the **Plan** tab gives them the keyboard: arrow keys then move through cells or rows. Clicking the editor gives the keyboard back to the script. **Esc** closes the topmost thing first: an open menu or dialog, then the find bar while it has the keyboard, then the result filter, and only then does it cancel a running query.

## Next steps

- [Connect to SQL Server](/connect/).
- Learn the [editor](/editor/).
- See every shortcut in the [shortcut reference](/reference/shortcuts).
