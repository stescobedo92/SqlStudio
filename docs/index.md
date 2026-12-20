---
layout: home
title: SQL Studio
titleTemplate: A desktop SQL client for SQL Server and Azure SQL

hero:
  name: SQL Studio
  text: A desktop SQL client for SQL Server and Azure SQL
  tagline: Browse objects, edit and run T-SQL, read plans and ask an AI assistant for help, in one fast native window. A local SQLite sample lets you try everything without a server.
  image:
    src: /sql-studio.png
    alt: SQL Studio icon
  actions:
    - theme: brand
      text: Get started
      link: /guide/
    - theme: alt
      text: Download
      link: https://github.com/stescobedo92/SqlStudio/releases/latest
    - theme: alt
      text: GitHub
      link: https://github.com/stescobedo92/SqlStudio

features:
  - icon: 🗂️
    title: Explorer, editor and results
    details: Object Explorer on the left, a T-SQL editor with GO batches above the results, and Results, JSON, Messages and Plan tabs below. Connect to SQL Server, Azure SQL or the SQLite sample.
    link: /guide/interface
    linkText: Tour the interface
  - icon: ✨
    title: AI assistant
    details: Use Codex CLI, Claude Code, Ollama or the OpenAI and Claude APIs. Ask mode helps you write SQL, Agent mode reads your database after you approve each task.
    link: /ai/
    linkText: Set up the assistant
  - icon: 🛡️
    title: Production guard
    details: Tag a connection as Development, Test or Production. On Production, anything that is not provably read-only waits for Run on Production, and an open transaction shows a badge.
    link: /run/production
    linkText: Protect Production
  - icon: 🔎
    title: Find, replace and go to
    details: Ctrl+F highlights every match with a count, Ctrl+H replaces, Ctrl+G goes to a line, and a SQL Server error offers Go to line in Messages.
    link: /editor/find-replace
    linkText: Search a script
  - icon: 🧹
    title: Format SQL
    details: Ctrl+Shift+F lays out the selection or the whole script with the T-SQL parser. Identifiers and literals stay exactly as typed, and one Ctrl+Z undoes it.
    link: /editor/formatting
    linkText: Format a script
  - icon: 💡
    title: Autocompletion
    details: Tables, views and procedures after FROM, JOIN or EXEC, and the columns of an alias after you type a dot. Accepting a suggestion never runs anything.
    link: /editor/autocomplete
    linkText: Complete names
  - icon: 📊
    title: Sort, filter and summarize
    details: Sort loaded rows by any column, filter them as you type and select a range to see its count, sum, average, minimum and maximum, without querying again.
    link: /run/results
    linkText: Work with results
  - icon: 🧭
    title: Execution plans
    details: See estimated plans without running anything, include actual plans in a run, spot warnings such as implicit conversions and misestimates, and Explain a plan with the assistant.
    link: /performance/plans
    linkText: Read a plan
  - icon: 🕘
    title: Encrypted query history
    details: Every script you run from the editor, with its server, database, duration and row counts, saved on this computer and encrypted with a key in the system credential store.
    link: /run/history
    linkText: Find a past query
  - icon: 🌿
    title: Git panel
    details: Open, clone or create a repository, open its SQL files, commit the current tab, pull and push. SQL Studio asks before Git runs anything a repository defines.
    link: /git
    linkText: Version your scripts
---

<div class="home-shot">

![SQL Studio with Object Explorer, a sales query and its results](/screenshots/en/overview.png)

</div>

## Try a query

Start SQL Studio and select **New query** on **Local sample (SQLite)**. Paste this query and press **F5**:

```sql
SELECT City, COUNT(*) AS Orders, ROUND(SUM(Total), 2) AS Revenue
FROM Sales
GROUP BY City
ORDER BY Revenue DESC;
```

The sample is an in-memory database with 60 fictional sales, so you can try every feature that does not need a server. [Your first query](/guide/first-query) walks through it step by step.

## Where to go next

- **New to SQL Studio?** [Install it](/guide/install), then follow [Your first query](/guide/first-query) and [The interface](/guide/interface).
- **Connect to your data:** [SQL Server](/connect/), [Azure SQL and Entra ID](/connect/azure), [saved connections](/connect/saved-connections) and [environment tags](/connect/environments).
- **Write and run SQL:** [the editor](/editor/), [executing scripts](/run/), [results](/run/results), [transactions](/run/transactions) and the [Production guard](/run/production).
- **Explore a database:** [Object Explorer](/explore/), [scripting objects](/explore/scripting) and [reports](/explore/reports).
- **Make queries faster:** [execution plans](/performance/plans), [I/O and time statistics](/performance/statistics) and [Explain with AI](/performance/explain).
- **Get help from AI:** [set up the assistant](/ai/), [Ask](/ai/ask), [Agent](/ai/agent) and [what the provider receives](/ai/privacy).
- **Learn by doing:** step-by-step [tutorials](/tutorials/), plus the [keyboard shortcuts](/reference/shortcuts) and [FAQ](/reference/faq).
