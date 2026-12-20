---
title: Snippets
description: Insert T-SQL and SQLite templates with placeholders from Ctrl+J, autocompletion or the command palette, move between placeholders with Tab, and save, edit and delete your own snippets.
---

# Snippets

A snippet is a SQL template with placeholders, such as an `UPDATE` wrapped in a transaction that checks how many rows changed. Inserting one only puts text in the editor. Nothing runs until you press **F5**, with every usual check, including the [Production guard](/run/production).

**What you'll learn**

- The three ways to insert a snippet.
- How to fill in its placeholders with **Tab**.
- What the built-in library contains, for SQL Server and for the sample.
- How to save, edit and delete your own snippets, and where they are stored.

## Insert a snippet

### From the snippet picker

1. Place the caret where the SQL should go, or select text to replace.
2. Press **Ctrl+J** or choose **Edit → Insert snippet…**.
3. Type part of a title or a prefix, such as `upd`, to filter the list. **Up** and **Down** move.
4. Press **Enter** or click a row.

![The snippet picker on a SQL Server connection, listing the built-in snippets with their descriptions and prefixes](/screenshots/en/snippets-picker.png)

Your own snippets come first, marked **my snippet**, followed by the built-in ones, marked **snippet**. Each row shows the title, a description and the prefix. **Esc** closes the picker, **Ctrl+J** closes it too, and **Ctrl+Shift+P** turns it into the full [command palette](/editor/palette).

### From autocompletion

Type a prefix where a statement can start, for example `upd`, and press **Ctrl+Space**. Matching snippets join the suggestion list, marked **snippet**, after the names and keywords that start with the same letters, so **Enter** right after `upd` still inserts `UPDATE`. Choose the snippet with **Down**, then press **Enter** or **Tab**: the prefix you typed is replaced by the snippet.

Snippets are offered only where any word may go. After `FROM`, `JOIN`, `EXEC` or a `.`, the list shows objects or columns, and inside a `[` or `"` it shows names only. See [Autocompletion](/editor/autocomplete).

### From the command palette

**Ctrl+Shift+P** lists every snippet with the commands and the other items. Choosing one inserts it, exactly like the picker.

## Fill in the placeholders

After the insertion, the first placeholder is selected. While the snippet is active, the status bar reads **Placeholder 1/5 · Tab next · Shift+Tab back · Esc ends**.

| Key | What it does |
| --- | --- |
| Type | Replaces the selected placeholder. The placeholder grows as you type. |
| **Tab** | Selects the next placeholder. After the last one, ends the snippet with the caret where the snippet ends. |
| **Shift+Tab** | Selects the previous placeholder |
| **Enter** on the last placeholder | Ends the snippet with the caret where it ends, without a new line. On any other placeholder, **Enter** starts a new line as usual. |
| **Esc** | Ends the snippet and leaves the text and the caret as they are |

![An UPDATE snippet inserted on SQL Server: the table placeholder holds #Orders and the column placeholder is selected](/screenshots/en/snippet-placeholders.png)

A few more rules:

- The suggestion list keeps priority. While it is open, **Tab** and **Enter** insert the suggestion. Press **Tab** again to go to the next placeholder.
- Clicking elsewhere, moving the caret out of the placeholder, switching tabs or an edit that reaches another placeholder also ends the snippet.
- Once the snippet has ended, **Tab** and **Shift+Tab** indent and outdent as usual. See [Formatting and line editing](/editor/formatting#line-editing-shortcuts).
- Lines after the first take the indentation of the line where you insert the snippet.
- One **Ctrl+Z** removes the whole snippet.

## The built-in library

SQL Studio picks the dialect from the connection: T-SQL on SQL Server and Azure SQL, SQLite on the [local sample](/guide/first-query). Titles and descriptions follow the interface language. The SQL is the same in both languages.

| Prefix | Title | SQL Server and Azure SQL | Local sample (SQLite) |
| --- | --- | --- | --- |
| `sel` | Select the first rows | `SELECT TOP (100) … WHERE … ORDER BY …` | `SELECT … WHERE … ORDER BY … LIMIT 100` |
| `ins` | Insert a row | `INSERT INTO … (…) VALUES (…)` | The same |
| `upd` | Update rows in a transaction | `UPDATE` in a transaction that commits only when `@@ROWCOUNT` is right, and otherwise rolls back and raises an error with `THROW` | `UPDATE` in a transaction, then `SELECT changes()`. You run `COMMIT;` or `ROLLBACK;` yourself. |
| `del` | Delete rows in a transaction | The same pattern with `DELETE` | The same pattern with `DELETE` |
| `merge` | Merge rows from a source | `MERGE … WHEN MATCHED … WHEN NOT MATCHED BY TARGET …` | `INSERT … ON CONFLICT (…) DO UPDATE SET …` |
| `try` | Run statements with TRY/CATCH | `BEGIN TRY` with a transaction, and a `CATCH` block that rolls back and rethrows with `THROW;` | Not offered: SQLite has no `TRY`/`CATCH` |
| `cte` | Common table expression | `WITH … AS (…) SELECT …` | The same |
| `page` | Page through rows | `ORDER BY … OFFSET … ROWS FETCH NEXT … ROWS ONLY` | `ORDER BY … LIMIT … OFFSET …` |
| `table` | Create a table | `CREATE TABLE` with an `IDENTITY` column and a named clustered primary key | `CREATE TABLE` with an `INTEGER PRIMARY KEY` |
| `index` | Create an index | `CREATE NONCLUSTERED INDEX … INCLUDE (…)` | `CREATE INDEX` |
| `temp` | Create a temporary table | `CREATE TABLE #…` | `CREATE TEMP TABLE` |
| `drop` | Drop a table if it exists | `DROP TABLE IF EXISTS` | The same |

The `upd` snippet on SQL Server, before you fill it in:

```sql
BEGIN TRANSACTION;

UPDATE dbo.TableName
SET ColumnName = NewValue
WHERE Id = 0;

IF @@ROWCOUNT = 1
    COMMIT TRANSACTION;
ELSE
BEGIN
    ROLLBACK TRANSACTION;
    THROW 50000, N'Unexpected number of rows. Nothing was changed.', 1;
END;
```

Replace `1` after `@@ROWCOUNT` with the number of rows you expect to change. If the `WHERE` clause matches a different number, the change is rolled back and **Messages** shows the error.

::: warning Review every placeholder
A snippet's defaults, such as `WHERE Id = 0`, are examples, not safe values. Read the whole statement before you press **F5**.
:::

## Save your own snippets

1. Select the SQL in the editor.
2. Choose **Edit → Save selection as snippet…**. The item is gray while nothing is selected.
3. Type a **Title**, press **Tab**, and type a **Prefix**: 1 to 32 letters, digits or underscores.
4. Click **Save**. The status bar says **Snippet saved.**

![The Save selection as snippet dialog with a title, a prefix and the first line and size of the selected SQL](/screenshots/en/snippet-save.png)

The dialog shows the first line of the selection and its size. Saving only stores the text: it never runs it.

### Placeholders in your snippets

Your SQL is saved as selected, so you can type placeholders into it before you save:

| Write | Result |
| --- | --- |
| `${1:dbo.Orders}` | Placeholder 1, filled with `dbo.Orders` |
| `${2}` or `$2` | Placeholder 2, empty |
| `$0` | Where the caret ends after the last placeholder |
| `\$` | A literal `$`. Needed only before a digit or `{`, as in `\$1`. |
| `\}` inside a default | A literal `}` |

**Tab** visits placeholders by number: 1, 2, 3 and so on. A number used twice gives two placeholders, visited in text order.

### Change, edit and delete

- **Change the SQL:** insert the snippet, edit it, select it and save it again with the same prefix. A new snippet with the prefix of one of yours replaces it.
- **Edit:** in the picker (**Ctrl+J**), click **Edit** on one of your snippets. **Edit snippet** changes its title and prefix. The SQL stays as it is.
- **Delete:** click **Delete** on one of your snippets, then **Delete** in **Delete snippet?**.

Your prefix may match a built-in one. Both appear, yours first.

| Message | Cause |
| --- | --- |
| **Select the SQL to save as a snippet.** | Nothing is selected. |
| **Enter a value.** | The title is empty. |
| **Enter a title of up to 80 characters.** | The title is too long. |
| **Use 1 to 32 letters, digits or underscores.** | The prefix is empty, too long, or has a space or another sign. |
| **A snippet holds 1 byte to 64 KiB of SQL.** | The selection is blank or larger than 64 KiB. |
| **Keep up to 200 snippets. Delete one first.** | You already have 200 snippets. Saving with an existing prefix still works. |
| **Another snippet uses this prefix.** | **Edit** gave a snippet the prefix of another one of yours. |

## Where your snippets are stored

Your snippets are saved in `snippets.json`, next to `connections.json` in the local configuration folder. See [Files and storage](/reference/files#snippets-json). The file is plain JSON, not encrypted, so keep passwords and other secrets out of your snippets. SQL Studio reads it the first time you open the picker, the palette or the suggestion list.

If the file is damaged or over the limits, SQL Studio keeps the built-in snippets, says **Could not load snippets.json. Fix or delete it to keep your snippets.** and never overwrites the file. Saving then says **Fix or delete snippets.json first. SQL Studio never replaces a file it cannot read.**

## Limits

| What | Limit |
| --- | --- |
| Your snippets | 200 |
| SQL in one snippet | 64 KiB |
| Title | 80 characters, one line |
| Prefix | 1 to 32 letters, digits or underscores |
| Placeholders that **Tab** visits | 64 per snippet. Later ones keep their text. |

## Next steps

- [Autocompletion](/editor/autocomplete)
- [Command palette](/editor/palette)
- [Transactions](/run/transactions)
