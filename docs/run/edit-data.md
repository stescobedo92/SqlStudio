---
title: Edit data in the grid
description: Edit, add and delete rows of a SQL Server result in the grid, review the parameterized statements, and apply them in one transaction with optimistic concurrency checks, the Production confirmation and the query history.
---

# Edit data in the grid

When a result comes from one table with a key, you can change its rows in the grid: edit cells, set `NULL`, add rows and delete rows. Nothing reaches the server until you choose **Apply**. Then every change runs in one transaction, as parameterized statements that must each change exactly one row.

**What you'll learn**

- Which results you can edit, and which columns stay read-only.
- How to edit, add, delete and revert rows.
- How to review the statements before they run.
- What **Apply** checks, and what happens when a row changed meanwhile.
- How editing works with Production connections, open transactions and the query history.

## Which results you can edit

SQL Studio offers editing for a result set only when all of these hold:

- The connection is SQL Server or Azure SQL. The SQLite sample can't be edited.
- Every column of the set comes from **one** base table. Joins, unions and results that combine tables are read-only. Expressions and aggregates may appear, but their columns are read-only.
- The table has a **primary key**, or a **unique key on NOT NULL columns**, and every key column is in the result.
- The table is in the session's current database, or it is a temporary table of the session (`#work`). Tables of other databases and global temporary tables (`##work`) are read-only.
- The batch that produced it doesn't start with `CREATE` or `ALTER`.

SQL Studio learns this from the column metadata SQL Server sends with the rows, and confirms it with a read of the table's catalog views, with fixed SQL and the names as parameters. Both happen as part of your run; nothing runs on its own.

For example, `SELECT Id, Name, City FROM #Customers ORDER BY Id;` is editable when `Id` is the key, `SELECT Name, City FROM #Customers;` is not, because the key is missing, and `SELECT c.Name, o.Total FROM … JOIN …` is not either.

When a result is editable, the bar above the grid shows **Edit rows** on the right.

### Read-only columns

Even in an editable result, these cells can't be edited. Select one and press **F2** to see why in the status bar.

| Cell | Why |
| --- | --- |
| A key column of a loaded row | The key identifies the row. A new row may set it. |
| Identity, computed, `rowversion` and generated (temporal) columns | SQL Server fills them. |
| An expression, such as `Total * 2 AS Twice` | It isn't a column of the table. |
| `xml`, `text`, `ntext`, `image`, `sql_variant`, `hierarchyid`, `geography`, `geometry` and other CLR types | SQL Studio can't compare or send these values safely. |
| A value shortened when it loaded (longer than 8,192 characters or 4,096 bytes) | The grid doesn't hold the stored value. |
| A cell of a row marked for deletion | Revert the row first. |

## Edit step by step

1. Run a query that returns rows of one keyed table, such as:

   ```sql
   SELECT Id, Name, City
   FROM #Customers
   ORDER BY Id;
   ```

2. Click **Edit rows** above the grid, or select a cell and press **F2**, or double-click a cell. The edit bar replaces the filter bar.

   ![The grid while editing: a changed City and Name in amber, a row struck through in red for deletion, a new green row at the end, and a cell editor open on a fourth cell](/screenshots/en/grid-edit.png)

3. Change cells:

   | To | Do this |
   | --- | --- |
   | Edit the selected cell | **F2**, **Enter**, a double-click, or just start typing |
   | Save the value | **Enter**, **Tab** (next column), **Up** or **Down**, or a click elsewhere |
   | Leave the cell as it was | **Esc** |
   | Set `NULL` | **NULL** in the edit bar, for a column that allows it |
   | Add a row | **+ Row** or **Insert** (also **Ctrl+Insert**). The row appears at the end, marked **+**. Columns you leave unset keep their default and show `DEFAULT`. |
   | Mark a row for deletion, or clear the mark | Select a cell in it and press **Delete**, or click the trash icon. A new row is removed instead. |
   | Revert | **Cell**, **Row** or **All** (with the undo icon) |

   Changed cells turn amber, new rows green, and rows marked for deletion red and struck through. The loaded rows themselves never change: the grid draws your pending values on top of them.

4. Values are checked against the column's type as you save them, and the status bar names the column, its type and whether it allows `NULL` while you edit:

   | Type | Enter |
   | --- | --- |
   | `int`, `bigint`, `smallint`, `tinyint` | A whole number in the type's range |
   | `decimal`, `numeric`, `money` | A number with no more digits than the column holds |
   | `float`, `real` | A number such as `1.5` or `2E-3` |
   | `bit` | `true`, `false`, `1` or `0` |
   | `date` | `2026-12-20` |
   | `datetime`, `datetime2`, `smalldatetime` | `2026-12-20 10:30` or `2026-12-20 10:30:15.25` |
   | `time` | `10:30:15` |
   | `datetimeoffset` | `2026-12-20 10:30:00 +01:00` |
   | `uniqueidentifier` | `3f2504e0-4f89-11d3-9a0c-0305e82c3301` |
   | `binary`, `varbinary` | `0x0A0B` |
   | `char`, `varchar`, `nchar`, `nvarchar` | Text up to the column's length, spaces included |

   An invalid value keeps the cell editor open and the status bar explains what fits.

5. Click **Changes** to review the statements **Apply** will run.

   ![The Changes view: one DELETE, two UPDATEs and one INSERT, each with its row and a comment line with its parameter values](/screenshots/en/grid-pending-changes.png)

6. Click **Apply** or press **Ctrl+Shift+Enter**. The status bar reports, for example, **4 changes applied in one transaction.**

7. The grid still shows the rows as they loaded, with the applied values on top, and the edit bar offers **Refresh**. **Refresh** runs the query that loaded the grid again, through the same checks as any run. SQL Studio never reruns it on its own. A query with [parameters](/run/parameters) asks for their values again.

8. Click **Done** to leave editing. While changes wait to be applied, **Done** asks you to apply or revert them first.

## The statements Apply runs

**Apply** sends the changes to the driver as values, never as SQL. The driver reads the table's metadata again, checks every change against it, and builds one statement per change:

```sql
DELETE FROM [#Customers] WHERE [Id] = @k1 AND [Name] = @o1 AND [City] = @o2;
UPDATE [#Customers] SET [City] = @v1 WHERE [Id] = @k1 AND [City] = @o1;
INSERT INTO [#Customers] ([Id], [Name], [City]) VALUES (@v1, @v2, @v3);
```

- Every value is a parameter, typed like its column: `nvarchar(60)`, `decimal(10, 2)`, `datetime2(7)` and so on. Values are never written into the SQL text.
- Names are bracket-quoted with `]` doubled, so a column called `a]b` is written `[a]]b]`.
- The order is deletes, then updates, then inserts.
- An `UPDATE` changes only the edited columns and finds the row by its key and the **original values of the columns it changes**, written as `IS NULL` when the original was `NULL`.
- A `DELETE` finds the row by its key and the original values of every column the grid holds exactly.
- Each statement must affect **exactly one row**. SQL Studio reads the count with `@@ROWCOUNT` in the statement's own command, so `SET NOCOUNT ON` doesn't hide it.

### When a row changed meanwhile

If someone changed or deleted a row after it loaded, its statement matches no row. SQL Studio then **rolls back every change** of the apply, so none of them is kept, and tells you which row it was:

**Row 3 changed or was deleted since it was loaded, so its UPDATE matched no row. Nothing was applied.**

![The grid after a conflict: row 3 is tinted red, the edit bar repeats the message and the status bar is red](/screenshots/en/grid-edit-conflict.png)

Your pending changes stay as they were. Revert the row, or apply nothing and **Refresh** after **Revert all** to load the current values. A statement that matches more than one row, a constraint violation or a value the column can't hold also rolls everything back and names the row.

## Safety model

| Protection | How it applies to grid edits |
| --- | --- |
| Explicit action | Only **Apply** or **Ctrl+Shift+Enter** writes. Typing in the grid changes nothing on the server. |
| One transaction | All changes commit together or none does. |
| Exactly one row | Any statement that changes zero or several rows rolls everything back. |
| Optimistic checks | Original values in every `WHERE`, `NULL`-safe. |
| Parameters | Every value is a typed parameter; names are bracket-quoted. |
| Fresh metadata | The driver re-reads the table's columns and key before it runs anything, and refuses a column that no longer exists, became read-only or isn't the key it was. |
| Production | On a connection tagged **Production**, **Apply** always asks **Apply changes on Production?**, because grid changes always write. Only **Apply on Production** runs them; **Esc** and **Enter** never do. See [Production guard](/run/production). |
| One operation per connection | **Apply** doesn't start while the connection runs something else: it says **Wait for the running query to finish.** While it applies, **Run**, previews and lookups wait for it. |
| Open transactions | While the session has an open transaction (the **Open transaction** badge), **Apply** is refused: **Commit or roll back the open transaction first.** Grid changes never join your transaction; they always run in their own, and the driver checks `@@TRANCOUNT` again before it starts. |
| Query history | The apply is recorded like a run, as a readable script: a header, each statement and a comment line with its parameter values. The history is encrypted. |
| Same database | If the session's database changed since the rows loaded, **Apply** refuses rather than write to another table with the same name. |

A pending edit also protects the grid it belongs to: while changes wait in a tab, **Run** there says **Apply or revert the grid changes first.**, and a preview of the same table opens in a new tab.

::: warning Your permissions decide
SQL Studio writes with your login. SQL Server's permissions, triggers and constraints apply as for any other statement. A trigger may change other rows, and an `INSTEAD OF` trigger decides what really happens.
:::

## Limitations

- **SQL Server only.** The SQLite sample can't be edited.
- **Loaded rows only.** A result shows at most 1,000 rows; edit or page through larger tables in SQL.
- **Up to 5,000 changes per apply.**
- The comparison in the optimistic check follows the column's collation: a change that only alters the letter case, or trailing spaces, of a text value under a case-insensitive collation is not detected as a conflict.
- A batch that starts with `CREATE` or `ALTER`, or a batch repeated with `GO n`, doesn't offer editing, because SQL Studio reads the base tables only where it can do so without changing the batch.
- Sorting and filtering work while you edit. **Copy**, **CSV** and **JSON** show the rows as loaded, without pending values.
- A new row's default values, identity values and computed columns appear after **Refresh**.

## Next steps

- [Results, JSON and messages](/run/results)
- [Transactions](/run/transactions)
- [Production guard](/run/production)
- [Keyboard shortcuts](/reference/shortcuts)
