---
title: Tutorials
description: A learning path through SQL Studio, from a first report on the built-in SQLite sample to execution plans, AI agent tasks and Git.
---

# Tutorials

Each tutorial is a guided task you can finish in one sitting. They go from a first report on the built-in sample to tuning a query with execution plans and running an AI agent task. Every page lists its level, how long it takes, what you need and what you will have at the end, then walks through numbered steps with runnable SQL, checkpoints and common mistakes.

::: tip Where to start
If you have never used SQL Studio, start with [Build a report on the sample](/tutorials/sample-report). It needs no server, no account and no setup: the **Local sample (SQLite)** connection is created on first launch.
:::

## Learning path

| # | Tutorial | Level | Time | Needs | You will learn |
| --- | --- | --- | --- | --- | --- |
| 1 | [Build a report on the sample](/tutorials/sample-report) | <Badge type="tip" text="Beginner" /> | 20 min | Nothing | `SELECT`, `WHERE`, `GROUP BY`, `ORDER BY` and `JOIN`, then sorting, filtering, totals and exports in the result grid |
| 2 | [Connect to LocalDB](/tutorials/localdb) | <Badge type="tip" text="Beginner" /> | 25 min | Windows | Install SQL Server Express LocalDB, connect with Windows authentication, create a practice database and explore it |
| 3 | [Write joins with autocompletion](/tutorials/joins-autocomplete) | <Badge type="warning" text="Intermediate" /> | 25 min | Tutorial 2 | Table and column suggestions, **Format SQL**, **Go to line** after an error, find and replace |
| 4 | [Batches and transactions](/tutorials/batches-transactions) | <Badge type="warning" text="Intermediate" /> | 30 min | Tutorial 2 | `GO` and `GO 3`, temporary tables, the **Open transaction** badge, commit versus roll back, nesting, disconnect and exit |
| 5 | [Work safely on Production](/tutorials/production) | <Badge type="warning" text="Intermediate" /> | 20 min | Tutorial 2 | Environment tags, the **Run on Production** confirmation and a preview → transaction → check → commit workflow |
| 6 | [Version scripts with Git](/tutorials/git-scripts) | <Badge type="warning" text="Intermediate" /> | 20 min | Git installed | Initialize or clone a repository, save a tab into it, **Commit tab**, **Pull**, **Push** and the trust prompt |
| 7 | [Tune a slow query](/tutorials/tune-query) | <Badge type="danger" text="Advanced" /> | 40 min | Tutorial 2 | Estimated and actual plans, I/O statistics, implicit conversions, misestimates, missing index suggestions and **Explain** |
| 8 | [Run an Agent task](/tutorials/agent-task) | <Badge type="danger" text="Advanced" /> | 30 min | An AI provider | Provider setup, **Ask** with schema, an **Agent** task with **Allow reads**, **Activity**, **Fix with Agent** and data sharing |

Tutorials 3 to 5 and 7 reuse the `SqlStudioPractice` database you create in [Connect to LocalDB](/tutorials/localdb). Any SQL Server you can write to works too, as long as it is a **test** instance: every script creates its own tables, and nothing touches system objects.

## Which engine does each tutorial use?

The built-in sample runs **SQLite** in memory. Some features read T-SQL with SQL Server's parser or ask SQL Server for its plans, so they need a real SQL Server connection.

| Feature | Local sample (SQLite) | SQL Server and Azure SQL |
| --- | --- | --- |
| Run queries, grid, JSON, CSV, history | Yes | Yes |
| Object Explorer, preview rows, **Script Table as** | Tables and views | All folders and reports |
| Autocompletion | Yes | Yes |
| **Format SQL** (Ctrl+Shift+F) | Script stays as typed | Yes |
| `GO` batch separators | No: the script is sent as one SQLite statement list | Yes |
| **Go to line** in **Messages** | No | Yes, outside procedures and dynamic SQL |
| **Open transaction** badge | Always reports no open transaction | Yes |
| Environment tags and the Production guard | The sample has no tag | Yes |
| Estimated and actual plans | No: the **Plan** tab says so | Yes |
| AI chat and agent tasks | Yes (SQLite dialect) | Yes |

## Before you begin

- Install SQL Studio from [GitHub Releases](https://github.com/stescobedo92/SqlStudio/releases/latest). See [Install](/guide/install) for each platform.
- Learn the layout in [The interface](/guide/interface): Object Explorer on the left, the editor above the results, the status bar at the bottom and the side panel for the AI chat or Git on the right.
- Keep [Keyboard shortcuts](/reference/shortcuts) open in another tab. On macOS, every shortcut written with **Ctrl** also works with **⌘**.

::: warning Practice on test data
The intermediate and advanced tutorials change data on purpose. Run them on LocalDB, a disposable container or another **test** server, never on a shared or production database. The [Work safely on Production](/tutorials/production) tutorial tags a practice connection as Production only to show the confirmation.
:::

## After the tutorials

- [Execution plans](/performance/plans) and [I/O and time statistics](/performance/statistics) cover every column and warning of the **Plan** tab.
- [Control access to your data](/ai/privacy) lists exactly what each AI provider receives.
- [Limits](/reference/limits) collects every size, row and time limit in one table.
- [FAQ](/reference/faq) answers the questions that come up most often while following these tutorials.
