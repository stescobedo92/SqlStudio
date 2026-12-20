---
title: Keyboard shortcuts
description: Every keyboard shortcut in SQL Studio, grouped by area (editor, find, run, results, panes, AI, plans and history), with the macOS equivalents.
---

# Keyboard shortcuts

Every shortcut on this page comes from SQL Studio's input handling. Shortcuts that act on the editor work while the editor has the keyboard focus. When a dialog, a menu, the suggestion list, the command palette or the query history is open, it receives the keys first.

::: tip macOS
SQL Studio treats **⌘** exactly like **Ctrl**: every shortcut written as **Ctrl+…** also works as **⌘…** on a Mac, for example **⌘N**, **⌘↩** (Ctrl+Enter) or **⌘⇧F** (Ctrl+Shift+F). **Ctrl** itself works too. Function keys such as **F5** may need **Fn**, depending on your keyboard settings.
:::

## Files and tabs

| Shortcut | macOS | Action |
| --- | --- | --- |
| **Ctrl+N** | **⌘N** | New query tab on the current connection |
| **Ctrl+O** | **⌘O** | Open a UTF-8 `.sql` file (up to 4 MiB) in a new tab |
| **Ctrl+S** | **⌘S** | Save the current tab as a file (**File → Save as…**). With a Git repository open, the dialog starts in its folder. |
| **Ctrl+W** | **⌘W** | Close the current tab. A tab with unsaved changes asks first. |
| **Ctrl+Tab** | **⌘Tab** is taken by macOS; use **Ctrl+Tab** | Next tab of the current connection |
| **Alt+F4** | No shortcut: use **File → Exit** | Exit, as shown in the **File** menu on Windows and Linux. SQL Studio asks first when something would be lost. |

## Editing

| Shortcut | macOS | Action |
| --- | --- | --- |
| **Ctrl+Z** | **⌘Z** | Undo |
| **Ctrl+Y** or **Ctrl+Shift+Z** | **⌘Y** or **⌘⇧Z** | Redo |
| **Ctrl+X** / **Ctrl+C** / **Ctrl+V** | **⌘X** / **⌘C** / **⌘V** | Cut, copy and paste |
| **Ctrl+A** | **⌘A** | Select all |
| **Ctrl+/** | **⌘/** | Add or remove `-- ` on the current or selected lines, as one undo step |
| **Tab** | **Tab** | Insert four spaces, or indent every selected line when the selection spans lines |
| **Shift+Tab** | **⇧Tab** | Outdent the current or selected lines |
| **Enter** | **↩** | New line that keeps the current line's indentation |
| **Ctrl+Left** / **Ctrl+Right** | **⌘←** / **⌘→** | Move by word. Add **Shift** to select. |
| **Ctrl+Backspace** / **Ctrl+Delete** | **⌘⌫** / **⌘⌦** | Delete the previous or next word |
| **Home** / **End** | **Home** / **End** | Start or end of the line. Add **Shift** to select. |
| **Ctrl+Home** / **Ctrl+End** | **⌘Home** / **⌘End** | Start or end of the script |
| **Page Up** / **Page Down** | **Page Up** / **Page Down** | Move the cursor one screen up or down. Add **Shift** to select. |
| **Ctrl+Shift+F** | **⌘⇧F** | Format SQL: the selection, or the whole script |
| **Ctrl+K** | **⌘K** | **Ask AI to edit…**: the selection, or the batch around the caret. Nothing is sent before **Enter**. |
| **Ctrl+J** | **⌘J** | **Insert snippet…**: open the snippet picker |
| **Ctrl+Shift+M** | **⌘⇧M** | Open the **Problems** panel of the [T-SQL analysis](/editor/analysis), or return to the results |
| Double-click | Double-click | Select a word |
| **Shift** + mouse wheel | **⇧** + scroll | Scroll horizontally |

## Find and go to line

| Shortcut | macOS | Action |
| --- | --- | --- |
| **Ctrl+F** | **⌘F** | Open the find bar. Selected text on one line becomes the search. |
| **Ctrl+H** | **⌘H** | Open the find bar with a **Replace** field |
| **Enter** or **F3** | **↩** or **F3** | Next match. **F3** also opens the find bar when it is closed. |
| **Shift+Enter** or **Shift+F3** | **⇧↩** or **⇧F3** | Previous match |
| **Tab** | **Tab** | Switch between the **Find** and **Replace** fields |
| **Esc** | **Esc** | Close the bar and return to the editor |
| **Ctrl+G** | **⌘G** | **Go to line…** |

**Aa** (match case), **ab** (whole word), **Replace** and **Replace all** are buttons in the bar. See [Find, replace and go to line](/editor/find-replace).

## Autocompletion

| Shortcut | macOS | Action |
| --- | --- | --- |
| **Ctrl+Space** | **⌘Space** may open Spotlight; use **Ctrl+Space** | Suggest names at the caret |
| **Up** / **Down** | **↑** / **↓** | Choose a suggestion |
| **Page Up** / **Page Down** | **Page Up** / **Page Down** | Move eight suggestions at a time |
| **Enter** or **Tab** | **↩** or **Tab** | Insert the suggestion |
| **Esc** | **Esc** | Close the list before anything else reacts to **Esc** |

With the list closed, **Tab** and **Enter** work as usual. The list also opens on its own after `alias.`, `table.` or `schema.`, and while you type a name after `FROM`, `JOIN`, `UPDATE`, `INTO`, `USING`, `APPLY`, `EXEC` or `EXECUTE`, or after a comma in a `FROM` list. See [Autocompletion](/editor/autocomplete).

## Snippets

| Shortcut | macOS | Action |
| --- | --- | --- |
| **Ctrl+J** | **⌘J** | Open or close the snippet picker. Type to filter, **Enter** inserts. |
| **Tab** | **Tab** | Next placeholder of the inserted snippet. After the last one, the snippet ends. |
| **Shift+Tab** | **⇧Tab** | Previous placeholder |
| **Enter** on the last placeholder | **↩** | End the snippet without a new line |
| **Esc** | **Esc** | End the snippet, keeping the text |

While the suggestion list is open, **Tab** and **Enter** insert the suggestion first. Once a snippet ends, **Tab** and **Shift+Tab** indent and outdent again. See [Snippets](/editor/snippets).

## Run and cancel

| Shortcut | macOS | Action |
| --- | --- | --- |
| **F5** or **Ctrl+Enter** | **F5** or **⌘↩** | Execute the selection, or the whole script when nothing is selected |
| **Esc** | **Esc** | Request cancellation of the running operation |
| **Esc**, again while cancelling | **Esc** | Close the session. The server rolls back any open transaction. |
| **Ctrl+L** | **⌘L** | Display the estimated plan of the selection or the whole script. Nothing runs. |
| **Ctrl+M** | **⌘M** | Include the actual plan in this tab's runs, or stop including it |
| **Ctrl+Shift+E** | **⌘⇧E** | **Export all rows…**: choose a format and a file, then run the selection or the whole script and write every row. See [Export all rows](/run/export). |

**Esc** does one thing at a time, in this order: close the suggestion list, close a menu or dialog, leave the AI message box, leave the find bar, end a snippet's placeholders, leave a grid cell you are editing, clear the result filter, close the find bar, and only then cancel a running operation.

## Results grid

| Shortcut | macOS | Action |
| --- | --- | --- |
| Click a cell | Click | Select it and give the grid the keyboard focus |
| Arrow keys | Arrow keys | Move between cells |
| **Shift**+click, **Shift**+arrow keys | **⇧**+click, **⇧**+arrows | Select a range. The bar shows its count, sum, average, minimum and maximum. |
| **Page Up** / **Page Down** | **Page Up** / **Page Down** | Move one screen |
| **Ctrl+C** | **⌘C** | Copy the selected cell's exact value, or the range with its column names |
| **Esc** | **Esc** | Clear the **Filter loaded rows** text |
| **Enter**, **Tab** or **Down** in the filter box | **↩**, **Tab** or **↓** | Leave the filter box and return to the grid |
| **Shift** + mouse wheel | **⇧** + scroll | Scroll horizontally |

Click a column header to sort ascending, again for descending, and a third time to restore the loaded order.

## Editing rows in the grid

These keys work while a result is being [edited](/run/edit-data) and the grid has the keyboard focus.

| Shortcut | macOS | Action |
| --- | --- | --- |
| **F2**, **Enter** or double-click | **F2**, **↩** or double-click | Edit the selected cell. **F2** or a double-click also starts editing an editable result. |
| Type | Type | Start editing the selected cell with what you type |
| **Enter** in a cell | **↩** | Save the value |
| **Tab** / **Shift+Tab** in a cell | **Tab** / **⇧Tab** | Save the value and move to the next or previous column |
| **Up** / **Down** in a cell | **↑** / **↓** | Save the value and move up or down |
| **Esc** in a cell | **Esc** | Leave the cell as it was |
| **Insert** or **Ctrl+Insert** | No Insert key: use **+ Row** | Add a row at the end |
| **Delete** | **⌦** | Mark the selected row for deletion, or clear the mark. A new row is removed. |
| Arrow keys, **Page Up** / **Page Down** | Same keys | Move between cells, new rows included |
| **Ctrl+Shift+Enter** | **⌘⇧↩** | **Apply** every pending change in one transaction |

**NULL**, the revert buttons and **Changes** are in the edit bar above the grid.

## JSON view

| Shortcut | macOS | Action |
| --- | --- | --- |
| **Up** / **Down** | **↑** / **↓** | Scroll one line |
| **Page Up** / **Page Down** | **Page Up** / **Page Down** | Scroll one screen |
| **Home** / **End** | **Home** / **End** | First or last line |
| **Left** / **Right** | **←** / **→** | Scroll horizontally |
| **Ctrl+C** | **⌘C** | Copy the JSON of the current result set |

## Plan tab

| Shortcut | macOS | Action |
| --- | --- | --- |
| **Up** / **Down**, **Page Up** / **Page Down**, **Home** / **End** | Same keys | Scroll the plan rows |
| **Ctrl+C** | **⌘C** | Copy the XML of the selected plan |

**F5**, **F8** and **F3** keep their usual meaning while the **Plan** tab has the focus.

## Panes and panels

| Shortcut | macOS | Action |
| --- | --- | --- |
| **F8** | **F8** | Show or hide Object Explorer |
| **Ctrl+R** | **⌘R** | Show or hide the results pane |

Drag the pane dividers to resize Object Explorer, the editor, the results and the side panel. The **AI chat** and **Git repository** panels open from the **View** menu, the toolbar and the status bar.

## Command palette

| Shortcut | macOS | Action |
| --- | --- | --- |
| **Ctrl+Shift+P** | **⌘⇧P** | Open or close **View → Command palette…** |
| Type | Type | Search commands, tabs, query history and, once you type, the objects of the active database |
| **Up** / **Down**, **Page Up** / **Page Down** | Same keys | Select an item. **Up** and **Down** wrap around. |
| **Enter** or click | **↩** or click | Choose it: a command acts as from its menu, a history entry opens in a new tab without running |
| **Ctrl+C** / **Ctrl+X** / **Ctrl+V** | **⌘C** / **⌘X** / **⌘V** | Copy, cut and paste in the search box |
| **Esc** | **Esc** | Close the palette |

See [Command palette](/editor/palette).

## Query history

| Shortcut | macOS | Action |
| --- | --- | --- |
| **Ctrl+Shift+H** | **⌘⇧H** | Open or close **Query → History…** |
| Type | Type | Search the SQL, server, database or error |
| **Up** / **Down**, **Page Up** / **Page Down** | Same keys | Select an entry |
| **Enter** or double-click | **↩** or double-click | **Open in new tab**. It never runs the SQL. |
| **Ctrl+C** | **⌘C** | **Copy SQL** of the selected entry (or the selected search text) |
| **Esc** | **Esc** | Close the dialog |

## Live Activity Monitor

| Shortcut | macOS | Action |
| --- | --- | --- |
| **Ctrl+Shift+A** | **⌘⇧A** | Open **Connection → Live Activity Monitor**, or switch to its tab |
| **Up** / **Down**, **Page Up** / **Page Down**, **Home** / **End** | Same keys | Select a session or query |
| **F5** | **F5** | Refresh now, and resume a paused monitor |
| **Ctrl+C** | **⌘C** | **Copy SQL** of the selected row |

Typing on the monitor's tab edits nothing. See [Live Activity Monitor](/explore/activity-monitor).

## Ask AI to edit

| Shortcut | macOS | Action |
| --- | --- | --- |
| **Ctrl+K** | **⌘K** | Open the prompt, or close it while you type |
| **Enter** in the prompt | **↩** | Send the instruction. Nothing is sent before. |
| **Esc** in the prompt | **Esc** | Close it. While waiting, stop the request and keep the instruction. |
| **Up** / **Down** with **Show request** open | **↑** / **↓** | Scroll the request |
| **Enter** in the review | **↩** | **Accept**: replace the SQL as one undo step. Does nothing when the proposal can only be copied. |
| **Esc** in the review | **Esc** | **Reject** |
| **Ctrl+C** in the review | **⌘C** | **Copy** the proposed SQL |
| **Up** / **Down**, **Page Up** / **Page Down**, **Home** / **End** | Same keys | Scroll the diff |

See [Ask AI to edit](/editor/ask-ai).

## Query parameters

| Shortcut | macOS | Action |
| --- | --- | --- |
| **Tab** / **Shift+Tab** | **Tab** / **⇧Tab** | Next or previous field: the type, the value and **NULL** of each row |
| **Up** / **Down** on a type | **↑** / **↓** | Step through the types of the list |
| **Up** / **Down** elsewhere | **↑** / **↓** | Previous or next row |
| **Space** on **NULL** | **Space** | Check or clear **NULL** |
| **Enter** | **↩** | **Run**, or choose the highlighted type while the type list is open |
| **Ctrl+A** / **Ctrl+C** / **Ctrl+X** / **Ctrl+V** | **⌘A** / **⌘C** / **⌘X** / **⌘V** | Select, copy, cut and paste in the field |
| **Esc** | **Esc** | Close the type list, or **Cancel**: nothing runs |

See [Query parameters](/run/parameters).

## AI chat

| Shortcut | macOS | Action |
| --- | --- | --- |
| **Enter** in the message box | **↩** | **Send** |
| **Esc** | **Esc** | Leave the message box |
| **Ctrl+C** / **Ctrl+X** / **Ctrl+V** in the message box | **⌘C** / **⌘X** / **⌘V** | Copy, cut and paste the message text |

Reviews such as **Allow this task?** and **Allow this query?** are confirmed with the mouse only.

## Dialogs and forms

| Shortcut | macOS | Action |
| --- | --- | --- |
| **Tab** / **Shift+Tab** in the connect dialog | **Tab** / **⇧Tab** | Next or previous field |
| **Enter** in the connect dialog | **↩** | **Connect** |
| **Ctrl+C** in **Details** of a connection error | **⌘C** | **Copy error** |
| **Enter** in **Details** | **↩** | **Back** |
| **Enter** in a single-field dialog (**Go to line**, **Filter objects**, **New Database**, Git dialogs, **Settings**) | **↩** | Accept |
| **Tab** in **Settings** | **Tab** | Move between **Model ID** and the API key |
| **Esc** | **Esc** | Close the dialog without changes |

::: warning Confirmations need a click
**Enter** never confirms a confirmation dialog. **Run on Production**, **Run anyway**, **Apply on Production**, **Commit**, **Roll back**, **Delete**, **Trust**, **Clear all** and **Roll back and exit** run only when you click them. **Esc** closes such a dialog without doing anything.
:::

## Mouse actions with a keyboard modifier

| Action | Result |
| --- | --- |
| Double-click a disconnected server in Object Explorer | Reconnect it |
| Right-click a server, database or object | Open its context menu. See [Menus](/reference/menus). |
| **Shift**+click in the editor | Extend the selection |
| **Shift**+click in the grid | Select a range of cells |
| **Shift** + wheel | Scroll horizontally in the editor, grid and JSON view |
