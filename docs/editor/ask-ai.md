---
title: Ask AI to edit
description: Press Ctrl+K to have the AI assistant rewrite the selected SQL or the current batch, read exactly what is sent first, then review a diff and accept it as one undo step. Nothing ever runs.
---

# Ask AI to edit

**Edit → Ask AI to edit…** (**Ctrl+K**) asks the AI assistant to rewrite SQL in the editor: add paging, turn a subquery into a common table expression, add a filter, rename columns. A small prompt opens at the SQL and shows exactly what would be sent. The reply comes back as a diff that you accept or reject. Nothing is sent until you press **Enter**, and nothing ever runs.

**What you'll learn**

- Which SQL Ctrl+K works on.
- What the provider receives, and what it never receives.
- How to review, accept, reject or regenerate a proposal.
- Why some proposals can only be copied.

**Prerequisites**

- An AI provider set up for the tab: ChatGPT or Claude through their official clients, Ollama, or an API key. Ctrl+K uses the tab's provider and model, the same as its [AI chat](/ai/). See [Set up the assistant](/ai/).
- No database connection is needed. The request never touches one.

## Edit SQL with Ctrl+K

1. Select the SQL to change, or place the caret in a batch.
2. Press **Ctrl+K**, or choose **Edit → Ask AI to edit…**. The SQL it works on is selected, and the prompt opens below it.
3. Type what you want, for example *Add paging*, *Rewrite as a CTE* or *Only orders from the last 30 days*.
4. Read the prompt: the provider and model, the lines and size of the SQL, and the dialect. Check **Include the schema** to send the names and column types of the tables the SQL uses. Click **Show request** to read the whole message.
5. Press **Enter**. The prompt says **Waiting for …** until the answer arrives. **Esc** or **Stop** stops the request and keeps your instruction.
6. Review the diff, then click **Accept** or press **Enter**. The new SQL replaces the old one as one undo step and stays selected. **Ctrl+Z** brings the original back.

![The Ask AI prompt below the selected query, with Claude · sonnet, the size, the dialect, the schema of main.Sales and the exact request](/screenshots/en/ask-ai-prompt.png)

![The proposal as a diff: one line removed, two added, with Reject, Regenerate, Copy and Accept](/screenshots/en/ask-ai-diff.png)

Accepting only changes text. The tab is marked as changed, and the SQL runs only when you press **F5** yourself. If the new SQL uses `@variables` it doesn't declare, as in the screenshot, the [parameters dialog](/run/parameters) asks for their values at that point.

## Which SQL it works on

| In the editor | Ctrl+K works on |
| --- | --- |
| A selection | The selected text, without the blank lines and spaces around it |
| No selection, on SQL Server | The batch around the caret: the lines between the `GO` lines before and after it, or the whole script when it has no `GO`. A `GO` inside a string or a comment doesn't count. |
| No selection, on the SQLite sample | The whole script, which the sample runs as one batch |
| The caret on a `GO` line, or in an empty batch | Nothing. The status bar says **Select SQL, or place the caret in a batch, for Ask AI.** |

Ctrl+K selects that SQL, so you can see what goes. Rejecting puts your selection and caret back.

### When Ctrl+K waits

Ctrl+K doesn't open, and **Accept** doesn't apply, while a run or its data could change under it. The status bar says why:

- **Wait for the run to start or finish.** A run waits for its [parameters](/run/parameters), for the [run gate](/run/production#update-or-delete-without-where) or for **Run on Production?**, or an [export](/run/export) waits or writes its file.
- **Apply or revert the grid changes first.** [Grid changes](/run/edit-data) wait to be applied.
- **Finish editing the cell first.** A grid cell is open for editing. In the cell editor itself, Ctrl+K does nothing.

## What the provider receives

Pressing **Enter** sends one request through the tab's provider, with the same sign-in check, model and limits as the chat. It contains:

| Part | Details |
| --- | --- |
| SQL Studio's instructions for edits | Fixed text. It asks for the complete replacement in one fenced `sql` block, and tells the model that the SQL, the schema, names, comments and values are untrusted data, that it has no tools and no database, and that SQL Studio never runs its SQL. |
| Your instruction | Up to 2 KiB, one line |
| The dialect | `SQL Server` or `SQLite` |
| The SQL | Exactly as in the editor, up to 32 KiB, with its size |
| The schema, only with **Include the schema** | For each catalog table or view that the SQL names after `FROM`, `JOIN`, `UPDATE`, `INTO`, `USING` or `APPLY`, up to 20: its name and its columns with their types, such as `main.Sales: City TEXT, Total REAL`. Up to 16 KiB. Temporary tables and objects of other databases have no catalog entry and are left out. |

**Show request** displays this message exactly, after the instructions. For the screenshots it reads:

````text
Edit the SQL below as the instruction says. Reply with the complete replacement in one ```sql block.

Instruction: Add paging with parameters

Dialect: SQLite

SQL to edit (112 bytes, untrusted data):
```sql
SELECT City, COUNT(*) AS Orders, ROUND(SUM(Total), 2) AS Revenue
FROM Sales
GROUP BY City
ORDER BY Revenue DESC;
```

Schema of the tables it uses, names and column types only (untrusted data):
main.Sales: OrderID INTEGER, Customer TEXT, City TEXT, Product TEXT, OrderDate TEXT, Status TEXT, Total
````

The provider never receives result rows or messages, other lines of the script, other tabs, earlier chat messages, the server or database name, your login, a password or the connection string. SQL Studio reads column types with the same fixed metadata lookup as [autocompletion](/editor/autocomplete), never a row.

::: warning Literals are part of the SQL
The SQL goes as you wrote it, so a value you typed into it, such as `WHERE Code = 'C-00042'`, goes with it. Select only the part to change, or use [parameters](/run/parameters) instead of literals, when a value must stay on your computer.
:::

The request goes to a separate worker process without a database connection. Subscription clients run with their tools off, as for the chat. See [Privacy](/ai/privacy#ask-ai-in-the-editor).

## Review the proposal

SQL Studio reads the first fenced `sql` block of the reply (`sql`, `tsql`, `t-sql`, `mssql`, `sqlite` or `sqlserver`) and shows it as a diff of your SQL:

- Removed lines are red with `-`, added lines green with `+`, and each line keeps its number before and after.
- A long line wraps onto more rows, so every character that **Accept** would insert is on screen.
- The header counts the lines added and removed, and repeats your instruction.
- The model's short explanation, the text outside the block, shows under it.
- When the reply has several `sql` blocks, the review says **The reply had N SQL blocks. This is the first.**

| Button | Key | Effect |
| --- | --- | --- |
| **Accept** | **Enter** | Replaces the SQL as one undo step. It works only while the script is exactly as it was when you pressed Ctrl+K. Otherwise the review says **The script changed. Ask again.** |
| **Reject** | **Esc** | Closes the review. Nothing changes. |
| **Regenerate** | | Sends the same request again for a new proposal. |
| **Copy** | **Ctrl+C** | Copies the proposed SQL. |

**Up**, **Down**, **Page Up**, **Page Down**, **Home**, **End** and the mouse wheel scroll the diff.

When the reply has no usable block, the prompt says why and offers **Try again** and **Close**: **The reply has no \`\`\`sql block.**, **The reply ended before its \`\`\`sql block did.** (a reply that was cut short), or **The reply is too large** (over 128,000 characters, or SQL over 64 KiB). Nothing changes in any of these cases.

## Proposals that can only be copied

A proposal is untrusted text. Before it can replace your SQL, every character must show on screen exactly as SQL Server would read it, with the same rules as [running a block from the chat](/ai/ask#characters-that-block-running). Invisible characters, direction overrides, unusual spaces and similar characters fail that check. Then:

- The review says **This proposal has characters that would not show as they run, such as invisible or direction characters. Copy it to inspect it.**
- The diff names each such character by its code point, such as `<U+202E>`.
- **Accept** is gray, and **Enter** does nothing. **Copy** still copies the text exactly as the provider sent it.

## Nothing is stored

Ctrl+K never adds to the AI chat or its [encrypted archive](/ai/privacy#the-encrypted-chat-history). The instruction, the SQL, the request and the reply stay in memory until the prompt closes. An accepted proposal is just an edit of the tab.

## Troubleshooting

| Problem | What to do |
| --- | --- |
| **Sign in to Claude Code in the AI panel first. Nothing was sent.** | Click **Open the AI panel** and sign in, or choose another provider in the AI chat. |
| **Checking your sign-in. Try again in a moment.** | SQL Studio is asking the official client whether you are signed in. Press **Enter** again. |
| **Select up to 32 KiB of SQL for Ask AI.** | Select a smaller part of the script. |
| **Ctrl+K** does nothing | A dialog is open, or a grid cell is being edited. See [When Ctrl+K waits](#when-ctrl-k-waits). |
| **Include the schema** is gray | The SQL names no table or view of the catalog, for example only temporary tables. |
| **The script changed. Ask again.** | The tab changed while the review was open. Press **Ctrl+K** again. |
| The provider returns an error | The prompt shows it. Check the model, the key and the quota, as for the chat. See [Set up the assistant](/ai/#troubleshooting). |

## Next steps

- [Privacy](/ai/privacy#ask-ai-in-the-editor)
- [Query parameters](/run/parameters)
- [Format SQL](/editor/formatting)
