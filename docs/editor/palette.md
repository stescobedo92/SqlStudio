---
title: Command palette
description: Search every menu command, your tabs, snippets, the query history and the objects of the active database from one box with Ctrl+Shift+P, and know what choosing each kind of item does.
---

# Command palette

The command palette is one search box for everything you can do from the menus, plus your tabs, your snippets, your recent queries and the objects of the current database. Press **Ctrl+Shift+P**, type a few letters and press **Enter**.

**What you'll learn**

- How to open the palette and what it lists.
- How it ranks matches.
- What choosing a command, a tab, a snippet, a history entry or an object does.

## Open the palette

Press **Ctrl+Shift+P** or choose **View → Command palette…**. Press **Ctrl+Shift+P** again, press **Esc** or click outside it to close it.

![The command palette open over the editor, listing menu commands with their menu and shortcut](/screenshots/en/palette.png)

Each row shows the kind of item on the left, its name, and on the right its menu or database and its shortcut. A check mark replaces the shortcut for an option that is on, such as the current theme.

## What it lists

| Kind | What you see | When |
| --- | --- | --- |
| **command** | Every item of the **File**, **Edit**, **View**, **Query**, **Git**, **Connection** and **Help** menus, in the current interface language, with its menu and shortcut | Always. An item that is gray in its menu right now, such as **Refresh catalog** while disconnected, is left out, and so are submenus. |
| **tab** | The other tabs of the current connection | Always |
| **snippet**, **my snippet** | The built-in [snippets](/editor/snippets) for the connection and your own, with their prefix on the right. A prefix finds its snippet like the title does. | Always |
| **history** | The first line of the 50 newest entries of the [query history](/run/history) | When you have run queries from the editor. An entry over 256 KiB is left out, because it can only be copied. |
| **table**, **view**, **procedure**, **function**, **synonym**, **sequence**, **trigger** | The objects of the active database, as `schema.name`, with the database name | As soon as you type something |

With an empty search, the items you chose recently come first, then the commands in menu order, the tabs, the snippets and the history.

## How matches are ranked

SQL Studio ignores case and compares what you type with each name in three steps. A better step always comes first:

1. **The name starts with it.** `copy` finds **Copy** before **Copy results**, shortest first.
2. **It is made of the beginnings of words, in order.** `est plan` and `dep` both find **Display estimated plan**, and `ordd` finds `dbo.OrderDetails`.
3. **Its letters appear in the name, in order.** `dsp` finds **Display estimated plan**. Tighter matches come first.

Items you chose recently move up within their step, so the command you use most is usually first after a couple of letters. SQL Studio remembers the last eight choices until you quit and never saves them.

![The palette after typing sal: the Sales view, the Sales.sql tab, the Select all command and a query from the history](/screenshots/en/palette-objects.png)

## Keys

| Keys | Action |
| --- | --- |
| Type | Search. Pasted text keeps its first line. |
| **Up** / **Down** | Move through the list. It wraps around at both ends. |
| **Page Up** / **Page Down** | Move one page of rows |
| **Enter** or a click | Choose the item |
| **Esc**, **Ctrl+Shift+P** or a click outside | Close the palette without doing anything |
| **Ctrl+C** / **Ctrl+X** / **Ctrl+V** | Copy, cut and paste in the search box |

## What choosing an item does

The palette closes and SQL Studio does exactly what the same click elsewhere would do. Nothing takes a shortcut around a check.

| Item | Same as | So |
| --- | --- | --- |
| A command | Clicking it in its menu | Every confirmation still appears. **Close tab** on a tab with unsaved changes asks **Close query** first, and **Execute** on a connection tagged **Production** still asks before a script that may change data. See [The Production guard](/run/production). |
| A tab | Clicking the tab | The tab becomes current. |
| A snippet | **Enter** in **Edit → Insert snippet…** | Its text is inserted at the caret and its first placeholder is selected. Nothing runs. |
| A history entry | **Open in new tab** in **Query → History…** | Its SQL opens in a new tab. It never runs: press **F5** when you are ready. |
| A table or view | Clicking it in Object Explorer | A preview tab runs `SELECT TOP (n) *` (`LIMIT n` on the sample), as a click in the tree does. |
| A procedure | Clicking it in Object Explorer | A new tab holds `EXEC` and a reminder to review the parameters. Nothing runs. |
| Another object | Clicking it in Object Explorer | **Properties** opens. |

The footer repeats the essentials: **Enter chooses · Esc closes · Commands act as in their menus · History opens without running**.

::: tip Nothing new runs from the palette
The palette adds no way to run SQL. The only commands that run anything are the ones that already do from their menus, such as **Execute**, and they keep every check of those menus.
:::

## Limits

| What | Limit |
| --- | --- |
| Rows in the list | 200 best matches. Ten are visible at a time in a tall window. |
| Search text | One line, 256 bytes |
| History entries | The 50 newest that can be opened |
| Recently chosen items | 8, for this session only |

**Ctrl+J** opens the same list with snippets only. See [Snippets](/editor/snippets).

## Next steps

- [Snippets](/editor/snippets)
- [Keyboard shortcuts](/reference/shortcuts)
- [Menus](/reference/menus)
- [Query history](/run/history)
