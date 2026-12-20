---
title: Run an Agent task
description: An advanced tutorial. Configure an AI provider, ask a schema question that fetches no results, run an Agent task that joins two tables through the real foreign key, follow its Activity, run and fix SQL from the chat, and decide what data the provider may see.
---

# Run an Agent task

<Badge type="danger" text="Advanced" /> · 30 minutes

SQL Studio's AI chat works in two modes. **Ask** helps you write SQL: the assistant can inspect the schema and validate queries, but never fetches their results. **Agent** can also run read-only queries, after you approve the task. In this tutorial you configure a provider, use both modes on the SQLite sample, and learn exactly what leaves your computer.

| | |
| --- | --- |
| **You need** | SQL Studio and one AI provider: a ChatGPT or Claude account with its official client installed, a local Ollama, or an OpenAI or Anthropic API key. |
| **You will have** | An answer built from real queries on the sample, the SQL that produced it, and a clear rule for when to share result values. |
| **Engine** | The **Local sample (SQLite)**. Everything works the same on SQL Server. |

::: warning Each call can count against your plan
An Agent task can make up to 12 model calls. Each call, including retries, can count against your subscription or API quota. Provider limits and any extra usage settings apply.
:::

## Step 1: Choose and configure a provider

Click **AI Chat** in the toolbar (or **View → AI chat**). The panel opens on the right. Open the provider picker at the top of the panel.

| Provider | How it connects | Setup |
| --- | --- | --- |
| **ChatGPT** | Your own ChatGPT account, through the official [Codex CLI](https://developers.openai.com/codex/cli/) | Install the Codex CLI. Click **Sign in with ChatGPT**, or run `codex login` in a terminal and choose ChatGPT. |
| **Claude** | Your own Claude account, through the official [Claude Code](https://code.claude.com/docs/en/setup) | Install Claude Code. Click **Sign in with Claude Code**, or sign in from a terminal with `claude auth login --claudeai`. |
| **Ollama · local** | A model running on this computer | Run Ollama on `127.0.0.1:11434` and enter the name of an installed model. |
| **OpenAI · API** | OpenAI's Chat Completions API | In **Settings**, enter an API key, or set `OPENAI_API_KEY` before you start SQL Studio. |
| **Claude · API** | Anthropic's Messages API | In **Settings**, enter an API key, or set `ANTHROPIC_API_KEY` before you start SQL Studio. |

![The AI chat panel asking to sign in through the official client](/screenshots/en/ai-sign-in.png)

For **ChatGPT** and **Claude**, finish the sign-in in your browser. If you signed in from a terminal, click **Refresh** in the panel. **You should see** **Signed in** under the provider, a model picker beside it and a **Settings** button.

Choose a model: **Auto · plan default** lets the client pick its default, the menu offers presets, and **Custom model…** opens **Settings**, where you can type any model ID. For the API providers, **Settings** also has **API key (or use environment variable)**. **Keys entered here are held in memory until exit**: SQL Studio never writes them to disk.

::: danger Ollama on a shared computer
SQL Studio sends Ollama requests to whatever process listens on `127.0.0.1:11434` and cannot tell Ollama from another program. On a computer you share, start Ollama under your own account before you choose it. A different process on that port would receive your prompts and schema, and its replies would direct the agent's reads.
:::

## Step 2: Open a tab on the sample

Each query tab has its own conversation. Click the **Sales.sql** tab of **Local sample (SQLite)**, or preview the `main.Orders` table so that a tab is bound to it. Next to **Ask** and **Agent**, the panel shows the active database, `main`.

## Step 3: Ask with schema

1. Select **Ask**.
2. Type: `Which columns link Orders to Customers and Products? Write a query that lists each order with the customer name and the product.`
3. Click **Send**.

Because the tab is connected, SQL Studio asks first: **Allow this task?** It names the database and server (`main · SQLite`), the provider, the model and the tab.

4. Select **Ask · inspect schema** (*Find tables and keys. Check SQL without retrieving rows.*) and click **Use schema**.

**You should see** the assistant search the catalog, inspect the columns and foreign keys of the tables it needs, and answer with an explanation and a SQL code block. If it validated its query, it checked the SQL against the database **without fetching a single row**.

![An Ask answer in the AI chat with a SQL code block](/screenshots/en/ai-ask.png)

Each code block has controls to copy it, insert it into the editor at the caret, or **Run** it. Inserting only adds text. Nothing runs until you press **F5** or approve a **Run**.

::: tip Share the editor text on purpose
Select **Attach current tab** under the message box to send the editor's text once with your next message. If you select some SQL first, the option becomes **Attach selection** and sends only that. Without it, the assistant sees the SQL dialect and what it discovers through the schema tools.
:::

## Step 4: Start an Agent task

1. Select **Agent**.
2. Type: `Show the first five orders and customers in separate grids, then join them using the actual foreign key.`
3. Click **Send**.

The approval opens again. This time:

4. Select **Agent · allow read-only queries** (*Inspect schema and run up to eight verified SELECTs.*).
5. Leave **Share up to 5 rows × 6 columns per result for analysis** cleared.
6. Read the two notes: **Without sharing, the model sees schema, diagnostics and rough counts.** and **Up to 12 model calls in 10 min. Changes need separate approval.**
7. Click **Allow reads**.

![The Allow this task? dialog with the target database, the Ask and Agent options and the sharing choice](/screenshots/en/ai-approval.png)

**Allow reads** is permission for this task only. The next message asks again.

## Step 5: Follow the Activity

While the task runs, the footer shows its live state, such as **Thinking** or **Run SQL**, and the elapsed time. **Stop** cancels the running request. Expand **Activity** in the answer to see every step:

| Activity step | Meaning |
| --- | --- |
| **Read catalog** / **Search tables and columns** / **Matches** | The assistant looked up names in the connected database and found candidates. |
| **Inspect columns** / **Columns** / **Foreign keys** | It read the columns and the declared foreign keys of a table or view. |
| **Model call** | One call to the provider, numbered against the limit of 12, with the model name. |
| **Preparing answer** | The final call, which writes the answer and cannot start another action. |
| **Validate SQL** | The database checked a proposed query before execution. |
| **Run SQL** / **Rows returned** | An approved read ran, and how many rows came back. |
| **Revise query** | A query was rejected or failed, and the assistant received a diagnostic to correct it. |
| **Blocked action** | A request was outside what the task allows, such as a write or the limit. |
| **Retrying response** | The provider cut a response short; SQL Studio discarded the incomplete step and asked again. |
| **Task incomplete** | The task ended before a final answer, for example at the limit. |

![An Agent task in the AI chat, with its Activity and result previews](/screenshots/en/ai-agent-task.png)

**You should see** three reads: the first five orders, the first five customers, and a join of `Orders` and `Customers` on `Orders.CustomerId = Customers.Id`, the foreign key declared in the sample. Each read shows a small preview in the chat and becomes a result set in the **Results** pane: switch between them with the arrows. The editor keeps your original script.

::: info What an agent read may do
An agent read is a single read-only query per step. It can name only tables and views the assistant inspected, plus common table expressions declared earlier in the same query (`WITH … SELECT`). It can call aggregate, string, date, math, conversion and JSON functions. Functions that return metadata, security or session details, or that call external models and services, are refused. A rejected query returns a diagnostic so the assistant can adjust its SQL.
:::

## Step 6: Understand the limits and retries

| Limit | Value |
| --- | --- |
| Model calls per task | 12, with one reserved for the final answer when the task reaches its limit |
| Read attempts per task | 8 |
| Time per task | 10 minutes |
| Retries of a response the provider cut short | Up to 2 |

If the provider cuts a response short, SQL Studio discards the incomplete instruction and can ask for a shorter, complete step. Completed reads and their grids remain available, and **Activity** identifies the interrupted step. When a task stops early, its answer says how many reads completed and asks you to review **Activity** before continuing.

## Step 7: Run a suggested query yourself

Ask a follow-up in **Ask** mode, for example `Write a query with the total quantity per product.`, approve it with **Use schema**, then click **Run** on the SQL block of the answer.

A separate review opens: **Allow this query?**

![The Allow this query? review of a SQL block from the chat, with Dismiss and Allow once](/screenshots/en/ai-run-block.png)

- It names the database and server, shows the SQL, and the mode: **Read only**.
- Right-to-left text appears in the order SQL Server reads it, so nothing can hide behind reversed characters.
- **Allow once** becomes available only after the end of the SQL has been on screen. Scroll down if you see **Scroll to the end to allow.**
- In **Ask** mode, the review says **Results stay in SQL Studio in Ask mode.**
- In **Agent** mode, it offers **Allow changes for this block only**, needed for any statement outside the supported read-only subset, and **Send *provider* up to 5 rows and 6 columns for an answer**.

Click **Allow once**. The result appears in the chat preview and in **Results**.

::: warning Approvals never permit writes
Task approval never allows writes. A block that changes data runs only through this per-block review, with **Allow changes for this block only** checked, and only in Agent mode. A block that contains invisible or ambiguous characters can be inserted into the editor, but it cannot run from the chat.
:::

## Step 8: Fix a failed query with the Agent

When a `SELECT` or `WITH` block you ran with **Run** fails, for example because the model guessed a column name, the answer gets a **Fix with Agent** button.

Clicking it fills the message box with an instruction to inspect the real columns and relationships, fix the failed query and run the corrected `SELECT`, followed by the failed SQL, and opens the task approval with **Agent · allow read-only queries** preselected. Review and click **Allow reads**. **You should see** **Activity** inspect the columns, then a corrected query that runs.

## Step 9: Share a result preview on purpose

By default, result **values** never leave SQL Studio. The model learns only whether each result is empty, has one row, has several rows or reached the display limit. A query that fails while reading rows reports a generic error.

When you want the model to analyze values, share them explicitly, in one of three ways:

| Where | Option | What is sent |
| --- | --- | --- |
| Task approval, Agent mode | **Share up to 5 rows × 6 columns per result for analysis** | For each read: the exact row count and up to 5 rows and 6 columns, with long values shortened |
| **Allow this query?**, Agent mode | **Send *provider* up to 5 rows and 6 columns for an answer** | The same preview for that one block |
| After a successful manual **Run** in Agent mode | **Send preview** | The SQL and its limited preview, as a follow-up question |

**Send preview** appears under the answer in **Agent** mode once a block you ran with **Run** succeeded without sharing. Click it and the assistant answers the original question using the approved result.

::: tip Signals still exist without sharing
Even without sharing, a model that set out to do so could infer a little about your data from whether results are empty, single or multiple. When that matters, use **Ask** mode or a database account with restricted permissions.
:::

## Step 10: Know what the provider receives

| Always sent | Sent for database tasks | Never sent |
| --- | --- | --- |
| Your question and up to five recent exchanges of the conversation, within the message size limit | Relevant schema information: names of tables, views, columns and foreign keys the assistant looked up | Result values, unless you share a preview |
| The SQL dialect (`SQLite` or `SQL Server`) | Generated SQL and validation codes | Database passwords, sign-in tokens and connection strings |
| Any attachment you selected: the tab, a selection or an execution plan summary | Result column names | Your query history |
| | The active object of a table preview, even with the SQL attachment off | |

Switching providers starts a fresh conversation in the tab. See [Control access to your data](/ai/privacy) for the full list.

## Step 11: Resume a conversation later

Click **History** in the AI chat panel. **Previous sessions** lists the saved conversations for the current connection and database, newest first, each with its opening question, provider, mode and local time. Click one to resume it; loading a chat never sends a prompt or runs SQL. **+** starts a new chat and **×** deletes a conversation after confirmation.

![The chat history for the current database](/screenshots/en/ai-chat-history.png)

SQL Studio keeps up to 50 conversations and 8 MiB of text, with up to 100 exchanges and 1 MiB per conversation, encrypted on this device. The archive leaves out SQL attachments, plan attachments, result grids, approvals, credentials and API settings.

## Common mistakes

| Symptom | Cause and fix |
| --- | --- |
| The panel keeps asking to sign in | The official client's session expired or is missing. Sign in again through the client, then click **Refresh**. SQL Studio never switches to an API key on its own. |
| **Wait for the current query.** | The connection is running something. Each connection runs one operation at a time. |
| **The database changed. Ask again in this database.** | You switched databases after the answer. A block runs only on the database it was written for. |
| No **Run** on a code block | The block is not SQL, or the assistant is still answering. |
| **Allow once** stays disabled | Scroll the review to the end of the SQL. |
| The agent did not see your edits | The editor text is sent only with **Attach current tab** or **Attach selection**. |

## Next steps

- [Ask mode](/ai/ask) and [Agent mode](/ai/agent) describe each mode in detail.
- [Tune a slow query](/tutorials/tune-query) ends with **Explain**, which attaches an execution plan to the chat.
- [Security and privacy](/security) summarizes what SQL Studio stores and sends.
