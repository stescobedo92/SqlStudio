---
title: Control access to your data
description: Exactly what each AI provider receives in Ask and Agent mode, how result values stay local unless you share a preview, what a model can still infer, and how the encrypted chat history works.
---

# Control access to your data

The AI assistant is useful because it sees your SQL and your schema. This page lists exactly what leaves your computer in each mode, what stays behind unless you choose to share it, and how SQL Studio stores conversations.

Two rules hold everywhere:

- **Result values stay local by default.** The model sees row values only when you choose a sharing option for that task or run.
- **Nothing is sent without you.** A request starts only when you press **Send**, **Send preview**, **Enter** in the [Ask AI](/editor/ask-ai) prompt, or approve a run with the sharing option checked.

## Where requests go

| Provider | Destination |
| --- | --- |
| **ChatGPT** | The Codex CLI on your computer, which sends the request to OpenAI under your ChatGPT account. |
| **Claude** | Claude Code on your computer, which sends the request to Anthropic under your Claude account. |
| **Ollama · local** | `127.0.0.1:11434` on your computer. |
| **OpenAI · API** | `api.openai.com`, with your API key and `store: false`. |
| **Claude · API** | `api.anthropic.com`, with your API key. |

Each vendor's own terms and data policies apply to what it receives. SQL Studio never adds the server name, your login, a password, a token or the connection string to a request. Your [query history](/run/history) is never sent to a provider.

## What every request contains

| Part | Details |
| --- | --- |
| Instructions | SQL Studio's fixed instructions for the assistant. They tell the model to treat SQL, schema, results and earlier messages as untrusted data, never as instructions. |
| Your message | Up to 96,000 bytes. |
| Recent conversation | Up to five earlier exchanges (questions and answers) of this tab's chat. Older ones are dropped first to stay within about 96,000 characters. A chat that started in another database is not carried over. |
| Dialect | `SQL Server` or `SQLite`. |
| Attachment, if you chose one | The current tab or the selection (up to 32 KiB), an execution plan summary (up to 16 KiB), or a run's error with the SQL that ran (up to 8 KiB of error and 16 KiB of SQL). |

What else is sent depends on the mode.

## Ask mode

### Without a connection

Only the parts above. The provider sees your question, the recent conversation and your attachment.

### With Use schema

When you approve **Ask · inspect schema** (**Use schema**) on a connected tab, each model call also receives a context that SQL Studio builds on your computer:

| Included | Not included |
| --- | --- |
| The names (`schema.name`) of tables and views that match your question, up to 20 per call | Row values |
| Search results: names of tables and views whose name or columns match a term, up to 40 | Row counts |
| Described objects: column names, data types, primary key columns and declared foreign keys, up to 200 columns and 32 keys per object | Your login, server and connection string |
| The table or view previewed in this tab | |
| For SQL the model proposed: a rejected statement and its diagnostic, such as `SQL Server 207` with a fixed explanation | |

SQL Studio validates the proposed SQL without reading rows, so no data is fetched.

### Running a block in Ask mode

When you run a block from an Ask chat (see [Ask mode](/ai/ask#run-a-block)), the result appears in the chat and in **Results** and stays on your computer. The review says so: **Results stay in SQL Studio in Ask mode.** There is no **Send preview** in Ask mode.

## Agent mode

With **Allow reads**, the model receives everything **Use schema** sends, plus, for each read that ran:

| Without sharing | With sharing (**Share up to 5 rows × 6 columns per result for analysis**) |
| --- | --- |
| The SQL that ran (up to 1,600 characters) | The same |
| The names of the first six columns | The same |
| A rough row count: `none`, `one`, `several` or `limit` | The exact number of rows and whether the result was cut |
| No values | Up to 5 rows and 6 columns, values over 96 characters shortened |
| A generic message if the read failed while returning rows | The specific error code |

The model also receives a list of the reads completed so far in the task. Activity steps, grids and timings stay on your computer.

### Reviewed runs and Send preview

A block you run from an Agent chat with **Allow once** shows its result locally first. Its preview reaches the model only if you:

- check **Send ‹provider› up to 5 rows and 6 columns for an answer** in the review, which sends it right after a successful run, or
- click **Send preview** afterwards.

Either way, the follow-up contains your original question, the SQL and a preview of the first result: up to 5 rows and 6 columns, values over 96 characters shortened, whether more rows existed and the number of rows affected. It never includes the database or server name. The whole follow-up is limited to 32 KiB.

## Execution plans

**Explain** in the **Plan** tab attaches a text summary of the plan, never its XML. Actual row counts and parameter values (compiled and runtime) are withheld unless you check the sharing option in the task approval, which then reads **Share 5 rows × 6 columns per result, plan row counts and parameters**. See [Explain a plan](/performance/explain#what-the-provider-receives).

## Errors

**Explain with assistant** in **Messages** attaches the error exactly as **Messages** shows it and the SQL that ran: the failing batch when SQL Server names its line, otherwise the selection or the whole script. Never the run's rows or its other messages. See [Explain an error](/ai/explain-error#what-the-provider-receives).

## Ask AI in the editor {#ask-ai-in-the-editor}

**Ctrl+K** sends one request, separate from the chat, when you press **Enter** in its prompt. It holds SQL Studio's fixed instructions for edits, your instruction, the dialect and the selected SQL or the batch around the caret (up to 32 KiB). With **Include the schema**, it also holds the names and column types of the catalog tables and views that the SQL uses (up to 16 KiB). **Show request** displays the message before you send it.

It never holds result rows or messages, the rest of the script, other tabs, earlier chat messages, the server or database name, or your login. The request goes to a worker without a database connection, and the answer is shown as a diff that never runs. Ctrl+K never writes to the chat archive. See [Ask AI to edit](/editor/ask-ai#what-the-provider-receives).

## What the model can still infer

Withholding values does not make the model blind. Even without sharing, it can learn:

- **Your schema**: table, view and column names, data types and keys, which can themselves be sensitive.
- **Literals in SQL**: values you typed into an attached script or a plan's statement text.
- **Rough counts**: whether each read returned no rows, one, several or hit the display limit. A model that set out to do so could write reads whose row band answers a yes-or-no question about your data, for example whether a customer with a given name exists.
- **Plan signals**: which operators are 10× or more off their estimate.
- **What you tell it**: your questions and the answers it gave, which stay in the conversation.

When this matters:

- use **Ask** mode, which never reads rows,
- connect with a database account that can read only what the task needs,
- use **Ollama · local**, which keeps everything on your computer, or
- leave the AI chat closed for that connection.

::: warning Prompt content is untrusted both ways
Names, comments and values in your database are sent as data. SQL Studio tells the model to treat them as untrusted, but a hostile value could still try to steer it. That is why every read is validated and every change needs your own review.
:::

## The encrypted chat history {#the-encrypted-chat-history}

SQL Studio saves completed conversations so you can resume them later.

![The chat history for the current database](/screenshots/en/ai-chat-history.png)

### Open and resume a chat

1. In the **AI Chat** panel, click **History**.
2. **Previous sessions** lists the chats for the current connection and database, newest first. Each row shows the opening question, then the provider, the mode (**Ask** or **Agent**) and the local time.
3. Click a row to resume it. If the chat is already open in a tab, SQL Studio switches to that tab. Otherwise it opens in the current tab.
4. **Back to chat** returns to the conversation. **+** starts a new one.

Loading a chat never sends a prompt or runs SQL. A restored chat carries no approvals: each query needs a new review, and the next message sends up to five recent exchanges as usual. You cannot switch chats while a request runs (**Finish the current request to switch.**).

### What is saved

| Saved | Never saved |
| --- | --- |
| Your questions and the assistant's answers, as text | SQL, plan and error attachments |
| The provider, model and mode | Result grids and previews |
| The time of the last change | Activity steps |
| Which connection and database the chat belongs to, as a SHA-256 hash of the sign-in method, server, user and database | Approvals |
| | Account credentials, API keys and settings |

Questions and answers can still contain sensitive text or values, for example a value you typed in a question or a number the model repeated from a shared preview.

### How it is protected

- The archive is encrypted with **XChaCha20-Poly1305**, using a random key stored in the operating system's credential store (Windows Credential Manager, macOS Keychain or a Linux Secret Service provider).
- Every save uses a fresh random nonce and replaces the file atomically.
- SQL Studio refuses to overwrite an archive it cannot authenticate, and never replaces the key of an existing archive.
- The file, `chat-history-v1.bin`, sits in SQL Studio's data folder beside the query history, which has its own key. See [Files and storage](/reference/files).

The footer of the history list says **Encrypted on this device**. If the credential store is unavailable, it says **Changes in memory only. Reopen to retry.** in red, and the **History** button turns red. Unlock the credential store and reopen **History** before you quit, or recent changes are lost. When you quit with unsaved chat changes, SQL Studio warns: **Chat history and other edits may be lost.**

### Limits

| Limit | Value |
| --- | --- |
| Conversations | 50 |
| Total text | 8 MiB |
| Per conversation | 100 exchanges and 1 MiB |

When a limit is reached, the oldest entries expire first. SQL Studio started saving chats in v0.5.0. Earlier versions kept no chat history.

### Delete a conversation

1. Open **History**.
2. Click **×** on the row (tooltip **Delete conversation**).
3. Confirm **Delete conversation?** (*This removes the chat from local history.*) with **Delete**.

A tab that showed that chat starts a fresh conversation. You cannot delete a chat while it has a request running.

## Checklist before you share

- [ ] Is the provider allowed to receive this data under your organization's rules?
- [ ] Does the database account have only the permissions the task needs?
- [ ] Do you need values at all, or is schema help (**Ask**) enough?
- [ ] If you share a preview, is 5 rows × 6 columns per result acceptable?
- [ ] Did you read the SQL of every run to the end?

## Next steps

- Review the full [security and privacy model](/security).
- Set up a local model with [Ollama](/ai/#ollama-on-this-computer).
- Learn the limits of [Agent tasks](/ai/agent).
