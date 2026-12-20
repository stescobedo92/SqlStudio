---
title: Introduction
description: What SQL Studio is, who it is for, what it can do and how it is built.
---

# Introduction

SQL Studio is a desktop query editor for **Microsoft SQL Server** and **Azure SQL Database**. Browse database objects on the left, write a script above the results and switch between the grid, JSON, server messages and execution plans without leaving the query tab. It runs on Windows, macOS and Linux, and it includes a local SQLite sample so you can try it without a server.

![SQL Studio with Object Explorer on the left, a sales query in the editor and its result grid below](/screenshots/en/overview.png)

This guide starts with installation and your first query, then works through connections, the editor, running scripts and reading results. Later sections cover Object Explorer, execution plans, the AI assistant and Git.

## Who it is for

- **Developers** who write T-SQL every day and want a native editor with batches, find and replace, autocompletion and a formatter.
- **Database administrators and support engineers** who check data on real servers, sometimes in Production, and want a guard before a script writes and a visible warning when a transaction stays open.
- **Analysts and learners** who want to explore data, sort and filter what a query returned and copy it to a spreadsheet. The built-in sample needs no server at all.

## Supported databases

| Target | How SQL Studio connects | Syntax you write |
| --- | --- | --- |
| SQL Server | Windows authentication, SQL authentication or Microsoft Entra ID | T-SQL |
| Azure SQL Database | Microsoft Entra interactive sign-in over encrypted TCP | T-SQL |
| Local sample | An in-memory SQLite database with 60 fictional sales | SQLite |

The sample is recreated every time its session opens, so you can change anything in it. Closing the session discards the changes.

## A tour of the features

| Area | What you can do | Read more |
| --- | --- | --- |
| Connections | Sign in with Windows, SQL Server, Microsoft Entra ID or Azure SQL. Profiles are saved and reconnect at startup. Tag a connection as Development, Test or Production. | [Connect](/connect/) |
| Editor | Syntax highlighting, `GO` and `GO n` batches, find and replace, go to a line, names suggested as you type and Format SQL. | [Editor](/editor/) |
| Running scripts | Run the selection or the whole script, see the first rows while the rest load, cancel with **Esc** and read server messages. | [Run and results](/run/) |
| Results | Sort, filter and summarize loaded rows, then copy them, export CSV or view them as JSON. | [Work with results](/run/results) |
| Safety | A badge for open transactions, a confirmation before a script that might write runs on Production, and an encrypted local query history. | [Transactions](/run/transactions), [Production](/run/production) |
| Object Explorer | Preview tables and views, inspect columns and keys, generate scripts and open read-only reports. | [Explore](/explore/) |
| Performance | Estimated and actual execution plans, I/O and time statistics, and a plan explanation from the assistant. | [Execution plans](/performance/plans) |
| AI assistant | Ask questions about your schema or let the agent run approved read-only queries, with your own ChatGPT or Claude account, a local Ollama model or an API key. | [AI assistant](/ai/) |
| Git | Open a repository, browse its SQL files, commit the current script, pull and push. | [Git](/git) |

::: info Versions
This guide describes SQL Studio v0.7.0. Find and replace, Format SQL, autocompletion, environment tags and the Production guard, open transaction tracking, sorting and filtering results, the query history and execution plans arrived in v0.7.0, so download that release or a later one to follow along. See the [changelog](/changelog) for what each release contains.
:::

## How SQL Studio is built

SQL Studio has two parts. The window is a native Rust application drawn with WarpUI. Database work happens in a separate .NET 10 process, the driver, which uses Microsoft SqlClient for SQL Server and Microsoft.Data.Sqlite for the sample.

```text
┌──────────────────────── SQL Studio window (Rust · WarpUI) ────────────────────────┐
│  Menus · Object Explorer · query tabs · editor · results · status bar · side panel │
└────────┬─────────────────────────┬─────────────────────────┬───────────────────────┘
         │  JSON over private pipes, one driver process per session                  │
┌────────▼─────────┐     ┌─────────▼────────┐      ┌─────────▼──────────┐
│ Driver (.NET 10) │     │ Driver (.NET 10) │      │ SQL parser (.NET)  │
│ SqlClient        │     │ Microsoft.Data.  │      │ T-SQL ScriptDom    │
│ → SQL Server or  │     │ Sqlite → sample  │      │ Production check · │
│   Azure SQL      │     │ in memory        │      │ Format SQL         │
└──────────────────┘     └──────────────────┘      └────────────────────┘
```

- Each connection runs its own driver process, so a slow query on one server never blocks another server.
- The window and the driver talk through private pipes, without network ports. SQL passwords travel through the same pipe and never appear in a command line.
- A separate parser process with no database connection reads T-SQL for the [Production check](/run/production) and [Format SQL](/editor/formatting). It parses scripts and never runs them.
- Settings, saved connections and the encrypted histories stay in your user profile. Passwords and encryption keys live in the operating system's credential store. See [Files and storage](/reference/files).

For a deeper look at the source layout, read [Architecture](/develop/architecture).

## Next steps

- [Install SQL Studio](/guide/install) on Windows, macOS or Linux.
- [Run your first query](/guide/first-query) on the local sample.
- [Take the interface tour](/guide/interface) to learn where everything is.
