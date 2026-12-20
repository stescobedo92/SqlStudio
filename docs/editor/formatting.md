---
title: Formatting and line editing
description: Lay out T-SQL with Format SQL (Ctrl+Shift+F) without changing a single token, and edit lines with Ctrl+/, Tab, Shift+Tab, Enter and word moves.
---

# Formatting and line editing

**Format SQL** lays out T-SQL with uppercase keywords, four-space indentation and each clause on its own line. It is careful by design: only whitespace and the case of keywords may change. Every identifier, literal and number stays exactly as you typed it, and a batch that can't be laid out under that rule stays as it is.

**What you'll learn**

- What Format SQL changes and what it never changes.
- How it treats `GO` batches, comments and syntax errors.
- The line editing shortcuts: **Ctrl+/**, **Tab**, **Shift+Tab**, **Enter** and word moves.

## Format a script

1. Select the part you want to format, or select nothing to format the whole script.
2. Press **Ctrl+Shift+F**, or choose **Edit → Format SQL**.

The status bar shows **Formatting…** while the parser works, then the outcome, such as **SQL formatted**. One **Ctrl+Z** undoes the whole format.

![An unformatted T-SQL query with lowercase keywords and clauses run together](/screenshots/en/format-before.png)

![The same query after Format SQL, with uppercase keywords, one select item per line and each clause on its own line, while count and sum keep their lowercase](/screenshots/en/format-after.png)

### Example

Before:

```sql
select a, b c, N'ñ' n, n'x' from [dbo].[t] t join dbo.u on t.id=u.id where x != 1.50 order by a desc
```

After **Format SQL**:

```sql
SELECT a,
       b c,
       N'ñ' n,
       n'x'
FROM [dbo].[t] t
     JOIN
     dbo.u
     ON t.id = u.id
WHERE x != 1.50
ORDER BY a DESC
```

Notice what stayed the same: the lowercase `n` prefix of `n'x'`, the brackets in `[dbo].[t]`, the alias without `AS`, and `1.50` with its trailing zero.

## What changes and what never changes

| Changes | Never changes |
| --- | --- |
| Keywords become uppercase: `select` → `SELECT` | Identifiers, quoted or not: `[dbo].[t]`, `myTable` |
| Indentation uses four spaces | String literals and their `N` prefix, in the case you typed: `N'ñ'`, `n'x'` |
| Each clause starts a line: `FROM`, `WHERE`, `GROUP BY`, `HAVING`, `ORDER BY`, `JOIN`, `OFFSET`, `OUTPUT` | Numbers as written: `1.50` stays `1.50` |
| Select lists, `WHERE` predicates and `SET` items go one per line | Variables: `@CustomerId` |
| Spaces around operators: `t.id=u.id` → `t.id = u.id` | The case of data type names: `CAST(x as int)` keeps `int` |
| Blank lines between statements | The case of function names: `count(*)` and `sum(o.Total)` stay lowercase |
| | Keyword spellings: `TRAN` stays `TRAN`, `EXEC` stays `EXEC` |
| | Semicolons: the ones you typed stay, and none are added |
| | `GO` lines, exactly as written |

More examples, each produced by the formatter itself:

::: code-group

```sql [Before]
begin tran; delete from t where id = 1; commit
```

```sql [After]
BEGIN TRAN;

DELETE FROM t
WHERE id = 1;

COMMIT
```

:::

::: code-group

```sql [Before]
;with c as (select 1 n) select n from c
```

```sql [After]
;WITH c
AS (SELECT 1 n)
SELECT n
FROM c
```

:::

::: code-group

```sql [Before]
select CAST(x as int) from t
```

```sql [After]
SELECT CAST (x AS int)
FROM t
```

:::

## How it works

1. SQL Studio splits the selection or script at `GO` lines. The `GO` lines and the whitespace around each batch stay exactly as written.
2. A separate parser process reads each batch with the T-SQL parser. It never connects to a database and never runs anything.
3. The parser lays out the batch, then SQL Studio compares the result with your text token by token. The result must contain the same tokens in the same order, apart from whitespace and keyword case.
4. If the comparison passes, the batch is replaced. If not, the batch stays exactly as typed.
5. Finally SQL Studio checks that the script still splits into the same batches with the same `GO n` counts. Otherwise nothing changes and the status bar says **Formatting would change the batches. The script stays as typed.**

## Batches that stay as typed

The T-SQL parser drops comments when it lays out a batch, so a batch with any comment is never reformatted. The same applies to a batch whose layout would need any change other than whitespace and keyword case. The status bar counts both:

```sql
select 1
  go 3 -- again

 select 2 -- note
GO
select 3
```

After **Format SQL**:

```sql
SELECT 1
  go 3 -- again

 select 2 -- note
GO
SELECT 3
```

The status bar says **SQL formatted · 1 batch with comments left as typed**. The `GO 3` line keeps its comment, because `GO` lines are never touched. The middle batch keeps its comment and its lowercase `select`.

An example of the other case: the parser would rewrite `total = 1` as `1 AS total`, which moves tokens, so this batch stays as typed:

```sql
select total = 1 from t
```

The status bar then says **1 batch left as typed to keep its exact tokens**.

::: tip Format around comments
To format a commented script, move the comments to their own batch or remove them, format, and put them back. Or select only the statements without comments and format the selection.
:::

## Messages you may see

| Status bar | Meaning |
| --- | --- |
| **SQL formatted** | At least one batch changed. |
| **Nothing to change** | The script was already laid out this way. |
| **Syntax error · line 4: …** | A batch doesn't parse. The script stays unchanged. The line counts from the top of the editor. |
| **Invalid GO on line 7. Use GO or GO followed by a positive integer.** | Fix the `GO` line first. |
| **No SQL to format** | The selection or script is empty. |
| **The script changed while formatting. Try again.** | You edited the tab before the result arrived. |
| **Files are limited to 4 MiB.** | The formatted script would exceed the editor limit. |
| **Format SQL reads T-SQL. The SQLite sample uses SQLite syntax, so its script stays as typed.** | Format SQL isn't available on the local sample. |

## Line editing shortcuts

These shortcuts work on SQL Server connections and on the sample alike.

| Keys | Action |
| --- | --- |
| **Ctrl+/** | Comment or uncomment the current line or every selected line with `-- `. |
| **Tab** | Insert four spaces. With a selection that spans lines, indent every selected line by four spaces. |
| **Shift+Tab** | Outdent the current line or every selected line by up to four spaces or one tab. |
| **Enter** | Start a new line with the same indentation as the current one. |
| **Ctrl+Left** / **Ctrl+Right** | Move by word. Add **Shift** to select. |
| **Ctrl+Backspace** / **Ctrl+Delete** | Delete the previous or next word. |

Each of these is a single undo step.

### Comment lines with Ctrl+/

Select these lines and press **Ctrl+/**:

```sql
    SELECT Id,
        Name
    FROM dbo.Customers;
```

SQL Studio adds `-- ` at the indentation of the least indented line, so the block stays aligned:

```sql
    -- SELECT Id,
    --     Name
    -- FROM dbo.Customers;
```

Press **Ctrl+/** again to remove the comments. The rules:

- Blank lines are left alone.
- If every non-blank line already starts with `--`, the shortcut removes `--` and one following space.
- If only some lines are commented, it comments every line first, so pressing it again restores the original.
- Without a selection, it toggles the current line and keeps the caret on the same character.

### Indent and outdent

Select several lines and press **Tab** to indent them all by four spaces, or **Shift+Tab** to outdent them. Empty lines don't get trailing spaces. Without a selection, **Tab** inserts four spaces at the caret and **Shift+Tab** outdents the current line.

### Word moves

**Ctrl+Left** and **Ctrl+Right** stop at the start and end of words. Letters, digits and underscores form words, accented letters included, so `b_c` and `ñandú` are single words. Runs of punctuation such as `.` or `,` count as their own stops.

## Next steps

- [Editing basics](/editor/)
- [Find and replace](/editor/find-replace)
- [Run queries](/run/)
