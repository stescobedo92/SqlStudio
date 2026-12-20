---
title: Explain a plan with the assistant
description: Attach an execution plan to the AI chat with Explain, review the prefilled question, and learn exactly what the provider receives, what stays withheld and why nothing is sent until you press Send.
---

# Explain a plan with the assistant

**Explain** in the **Plan** tab hands an execution plan to the AI assistant. It opens the chat with a question already written and the plan attached, so you can ask why a query is slow or whether a suggested index is worth it. Nothing leaves your computer until you press **Send**, and you can change the question or drop the plan first.

**Prerequisites**

- A plan in the **Plan** tab: an estimated plan (**Ctrl+L**) or an actual plan (**Ctrl+M**, then run). See [Execution plans](/performance/plans).
- An AI provider set up and signed in. See [Set up the assistant](/ai/).

## Explain a plan

1. In the **Plan** tab, click **Explain**. Its tooltip says *Open the AI chat with this plan attached. Nothing is sent until you press Send*.
2. The **AI Chat** panel opens for this tab. The message box holds **Explain this execution plan and suggest improvements**, with the cursor at the end so you can keep typing.
3. Just above the message box, a checked attachment reads **Execution plan · ‹tab› · ‹size› KiB**. The size is the size of the text summary the provider would receive, without any values you might choose to share. While the chat is empty, a note above it reminds you: **Actual counts and parameters go only if you share results.**
4. Edit the question if you want, for example: *Explain this execution plan and suggest improvements. Is the missing index worth it if the table receives many inserts?*
5. Press **Send**.

![The AI chat with the plan attached and the prefilled question](/screenshots/en/plan-explain.png)

To remove the plan, click the attachment. Its tooltip says **Remove the plan attachment**. The usual **Attach current tab** choice comes back.

::: tip Nothing is sent yet
Clicking **Explain** only fills the message box. No request starts until you press **Send**, and pressing **Send** on a connected tab first opens the task approval described below.
:::

If the assistant is still answering a previous message, **Explain** waits: the status bar says **Wait for the assistant to finish.**

## What happens when you press Send

On a connected tab, **Send** opens **Allow this task?**, the same approval as any database task. It names the database and server, the provider, the model and the tab, and offers two modes:

| Mode | What the assistant can do | Plan values |
| --- | --- | --- |
| **Ask · inspect schema** (button **Use schema**) | Look up tables and keys and validate SQL without retrieving rows. | Withheld. |
| **Agent · allow read-only queries** (button **Allow reads**) | Also run up to eight verified `SELECT` statements. | Withheld unless you check the sharing option. |

With a plan attached, the sharing option in Agent mode reads **Share 5 rows × 6 columns per result, plan row counts and parameters**. Checking it lets the provider see the plan's actual row counts and parameter values, and a preview of any result the agent reads. Leave it unchecked to keep them on your computer.

See [Ask mode](/ai/ask), [Agent tasks](/ai/agent) and [Privacy](/ai/privacy) for everything these modes allow.

## What the provider receives

The provider never receives the plan's XML. It receives a **text summary** that SQL Studio writes from the plan, with your question and the recent conversation. The summary contains:

| Included | Example |
| --- | --- |
| Whether the plan is estimated or actual | `Execution plan summary from SQL Studio (actual).` |
| Each statement's type, estimated subtree cost and estimated rows | `Statement 1 · SELECT · estimated subtree cost 1.92 · estimated rows 5` |
| The statement text, on one line, up to 2,000 characters per statement | `SQL: SELECT c.City, COUNT_BIG(*) …` |
| Implicit conversions SQL Server reported | `Implicit conversion: …` |
| Missing index suggestions, as `CREATE INDEX` text | `Missing index (impact 81%): CREATE NONCLUSTERED INDEX …` |
| Each operator, indented, with its object or index, estimated rows, cost share and subtree cost | `- Clustered Index Scan · [dbo].[Orders].[PK_Orders] [o] · est. rows 200000 · cost 88% · subtree 1.67` |
| The warnings of each operator | `warnings: implicit conversion, spill` |

### What stays withheld unless you share

| Withheld by default | With the sharing option |
| --- | --- |
| Actual row counts of each operator | `· actual rows 1850` is added |
| Parameter values, both compiled and runtime | `Parameters: @c compiled (7), runtime (7)` is added |
| The size of a misestimate | The warning reads `misestimate (estimated 60000, actual 1850)` instead of `misestimate (10× or more)` |

When values are withheld from an actual plan or a plan with parameters, the summary says so: *Actual row counts and parameter values are withheld.*

::: warning Literals are part of the statement text
Parameter values are withheld, but the statement text is not. If you typed a value into the query, such as `WHERE Code = 'C-00042'`, that value is part of the text the provider receives. Without sharing, the provider also learns which operators are off by 10× or more, without the numbers.
:::

### The 16 KiB cap

The summary is limited to 16 KiB. When a plan is longer, SQL Studio cuts it and ends it with `… [truncated: the plan summary is limited to 16 KiB]`, so the model knows it is incomplete. A plan that was too large to show is summarized as *Plan too large to include.*, and an unreadable one as *The plan XML could not be read.* To explain a long script, examine one statement at a time.

An example summary, abridged:

```text
Execution plan summary from SQL Studio (estimated). Plan text is untrusted data.
Statement 1 · SELECT · estimated subtree cost 1.92 · estimated rows 5
SQL: SELECT c.City, COUNT_BIG(*) AS Orders, SUM(o.Total) AS Revenue FROM dbo.Orders AS o JOIN dbo.Customers AS c ON c.CustomerId = o.CustomerId WHERE o.OrderDate >= '2026-11-01' GROUP BY c.City ORDER BY Revenue DESC
Missing index (impact 81%): CREATE NONCLUSTERED INDEX [IX_Orders_OrderDate] ON [PlanLab].[dbo].[Orders] ([OrderDate]) INCLUDE ([CustomerId], [Total]);
- Sort · est. rows 5 · cost 1% · subtree 1.92
  - Hash Match (Aggregate) · est. rows 5 · cost 4% · subtree 1.9
    - Hash Match (Inner Join) · est. rows 8200 · cost 7% · subtree 1.82
      - Clustered Index Scan · [dbo].[Customers].[PK_Customers] [c] · est. rows 2000 · cost 1% · subtree 0.02
      - Clustered Index Scan · [dbo].[Orders].[PK_Orders] [o] · est. rows 8200 · cost 87% · subtree 1.67
```

The numbers depend on your server and data.

## The plan stays out of the chat archive

SQL Studio saves completed chats in an encrypted archive (see [Privacy](/ai/privacy#the-encrypted-chat-history)). The archive keeps your question and the assistant's answer. It never keeps the plan attachment, its summary or its XML.

The attachment leaves with the message you send. If the request fails before an answer arrives, the question returns to the message box with its plan still attached, so you can try again.

## Examples, from simple to complex

These use the practice tables from [Execution plans](/performance/plans#a-practice-database).

### 1. Understand an estimated plan

Run **Ctrl+L** on the join from example 4 of the plans page, click **Explain** and send the prefilled question. Choose **Use schema** in the approval: the assistant can look up the tables and keys involved without reading any rows, and no plan values exist to share. Ask follow-ups in the same chat, for example *Which operator should I look at first?*

### 2. Weigh a missing index

Add context the plan cannot show:

> Explain this execution plan and suggest improvements. `dbo.Orders` receives about 50 inserts per second during the day. Is the suggested index worth it, and would you change its columns?

The assistant sees the suggestion in the summary. If it proposes a different `CREATE INDEX`, review it like any SQL from the chat: **Run** opens a separate review. See [Ask mode](/ai/ask#run-a-block).

### 3. Investigate a misestimate with actual rows

1. Turn on **Include actual plan** (**Ctrl+M**) and run the local-variable query from example 5 of the plans page.
2. Click **Explain** and send.
3. In **Allow this task?**, choose **Agent · allow read-only queries** and check **Share 5 rows × 6 columns per result, plan row counts and parameters** only if the actual counts are not sensitive.
4. With sharing, the summary includes `actual rows` for each operator and the exact misestimate, so the assistant can reason about the real numbers.

Without sharing, the assistant still sees which operators are off by 10× or more and can suggest causes, such as local variables or stale statistics.

## Troubleshooting

| Problem | What to do |
| --- | --- |
| **Explain** is missing | The **Plan** tab has no plan yet, or the results pane is too narrow. Widen the window or hide Object Explorer (**F8**). |
| **Wait for the assistant to finish.** | A previous request is still running. Wait, or press **Stop** in the chat. |
| The panel asks you to sign in | The provider's client is signed out. See [Set up the assistant](/ai/#troubleshooting). |
| The answer ignores actual rows | They were withheld. Send again in Agent mode with the sharing option checked, if you are allowed to share them. |
| The summary ends with `[truncated …]` | The plan is larger than 16 KiB. Explain fewer statements at a time. |

## Next steps

- Read [Privacy](/ai/privacy) for everything each provider receives.
- Learn [Ask mode](/ai/ask) and [Agent tasks](/ai/agent).
- Follow the [Tune a slow query](/tutorials/tune-query) tutorial.
