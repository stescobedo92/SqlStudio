---
title: Find and replace
description: Search the current script with match case and whole word, replace one match or all of them in one undo step, go to a line and jump to the line of a SQL Server error.
---

# Find and replace

The find bar searches the script in the current tab. It highlights every match, tells you where you are and replaces one match or all of them. **Go to line** and the error link in **Messages** move the caret to a line number.

**What you'll learn**

- How to search with **Aa** (match case) and **ab** (whole word).
- How **Replace** and **Replace all** work, and how to undo them.
- How to jump to a line, including the line of a SQL Server error, and when SQL Studio offers no link.

## Find text

1. Press **Ctrl+F**, or choose **Edit → Find…**.
2. Type what you're looking for.

![The find bar over the top right of the editor, searching for Monterrey with its three matches highlighted in the script](/screenshots/en/find-bar.png)

As you type, the bar highlights every match in the script and selects the first match from the caret onward. The counter shows your position, such as **3 of 12**. When the selection is not on a match, it shows the total, such as **12 matches**. **No results** appears in red when nothing matches.

| Keys or button | Action |
| --- | --- |
| **Enter** or **F3** | Next match |
| **Shift+Enter** or **Shift+F3** | Previous match |
| Arrows in the bar | Previous or next match |
| **Esc** or **×** | Close the bar and return to the editor |

The search wraps around: after the last match it continues from the top, and before the first it continues from the bottom.

::: tip Search for the selection
Select a word or a piece of a line before pressing **Ctrl+F**. The selected text becomes the search. This works for selections on one line, up to 4,096 bytes.
:::

## Match case and whole word

By default the search ignores case, including accented letters, so `año` finds `Año`, `año` and `AÑO`, and `café` finds `CAFÉ`. Two buttons refine it:

| Button | When on |
| --- | --- |
| **Aa** | Matches case exactly: `Orders` no longer finds `orders`. |
| **ab** | Matches whole words only. A match can't touch a letter, digit or underscore on either side. |

Whole word helps with short names. In this script, searching for `o` with **ab** on finds the alias and its three uses, not the o in `dbo` or `Orders`:

```sql
SELECT o.Id, o.Status
FROM dbo.Orders AS o
WHERE o.Status = N'Open';
```

## Replace

1. Press **Ctrl+H**, or choose **Edit → Replace…**. The bar adds a **Replace** field.
2. Type the search text in the first field and the replacement in the second. **Tab** moves between them.
3. Choose one of the buttons:

| Button | Action |
| --- | --- |
| **Replace** | Replaces the selected match and moves to the next one. If the selection isn't a match yet, it first selects the next match, so you can check it before pressing again. |
| **Replace all** | Replaces every match in the script at once. |

![The find bar with the replace field and the Replace and Replace all buttons](/screenshots/en/replace-bar.png)

**Replace all** reports the count in the status bar, such as **3 replacements**, and is a single undo step: one **Ctrl+Z** brings the whole script back.

### Example: rename an alias

Starting from the script above, rename the alias `o` to `ord`:

1. Press **Ctrl+H**.
2. Type `o` in the find field and turn on **Aa** and **ab**.
3. Type `ord` in the replace field.
4. Choose **Replace all**. The status bar shows **4 replacements**.

```sql
SELECT ord.Id, ord.Status
FROM dbo.Orders AS ord
WHERE ord.Status = N'Open';
```

With **ab** off, the same replacement would also change the `o` inside other words. Always check the counter before **Replace all**.

::: warning
**Replace all** also changes matches inside strings and comments. The `Open` inside `N'Open'` would change too if it matched. Use **Replace** to step through matches when that matters.
:::

## Go to a line

1. Press **Ctrl+G**, or choose **Edit → Go to line…**.
2. The **Go to line** dialog names the tab and its range of lines, such as `Query1.sql · 1–42`.
3. Type a **Line number** and choose **Go**, or press **Enter**.

![The Go to line dialog with the tab name, the line range and a line number field](/screenshots/en/go-to-line.png)

Numbers outside the script go to its first or last line, so `0` goes to line 1 and `99999` goes to the last line. Anything that isn't a number does nothing.

## Go to line from a SQL Server error

When SQL Server reports an error, **Messages** shows it and, when SQL Studio can map it to your script, offers **Go to line** with the line number. Choose it to put the caret on that line of the editor.

![The Messages tab with a SQL Server error and the Go to line button](/screenshots/en/error-go-to-line.png)

Run this script on SQL Server:

```sql
SELECT name
FROM sys.databases;

SELECT nam
FROM sys.databases;
```

The error names the invalid column `nam`. **Go to line 4** puts the caret on the second `SELECT`.

The link knows about batches and selections:

- **Batches:** in a script split with `GO`, SQL Server counts lines within each batch. SQL Studio adds the line where the batch starts, so the link points to the right line of the full script.
- **Selections:** when you run a selection, the line counts from the selection's first line, and the link points to the matching line of the full script.

```sql
PRINT 'Batch 1';
GO
PRINT 'Batch 2';
SELECT 1/0 AS Boom;
```

SQL Server reports the division by zero on line 2 of the second batch. SQL Studio offers **Go to line 4**.

### When there is no link

Some errors count lines of a different text than your script. SQL Studio offers no link for them rather than pointing to the wrong line:

| Error comes from | Why there is no link |
| --- | --- |
| Inside a stored procedure, function or trigger | SQL Server counts lines of the module's own definition. The message names the module and that line. |
| Dynamic SQL run with `EXEC (…)` or `sp_executesql` | SQL Server counts lines of the dynamic text. If the failing batch contains either form, SQL Studio offers no link for its errors. |
| The local SQLite sample | SQLite reports no line numbers. |
| A cancelled run | Nothing to point to. |

For example, after this script runs, the error comes from inside `dbo.AddNote`, so **Messages** names the procedure and its line but shows no button:

```sql
CREATE OR ALTER PROCEDURE dbo.AddNote @Body nvarchar(200)
AS
BEGIN
    INSERT INTO dbo.Notes (Body) VALUES (@Body);
END;
GO
EXEC dbo.AddNote @Body = NULL;  -- Body is NOT NULL
```

And here SQL Server counts lines of the string, so there is no link either:

```sql
DECLARE @sql nvarchar(max) = N'SELECT 1;
SELECT nam FROM sys.databases;';
EXEC sp_executesql @sql;
```

To find such an error, open the module or the dynamic SQL and use **Ctrl+G** with the line from the message.

## Shortcuts

| Shortcut | Action |
| --- | --- |
| **Ctrl+F** | Find |
| **Ctrl+H** | Find and replace |
| **Enter** or **F3** | Next match |
| **Shift+Enter** or **Shift+F3** | Previous match |
| **Tab** | Switch between the find and replace fields |
| **Esc** | Close the find bar |
| **Ctrl+G** | Go to a line |

## Next steps

- [Autocompletion](/editor/autocomplete)
- [Formatting and line editing](/editor/formatting)
- [Run queries](/run/)
