---
layout: home
title: SQL Studio
titleTemplate: A desktop SQL client for SQL Server and Azure SQL

hero:
  name: SQL Studio
  text: A desktop SQL client for SQL Server and Azure SQL
  tagline: Browse objects, write and run T-SQL, edit and export data, read plans, watch live activity and ask an AI assistant for help, in one fast native window. A local SQLite sample lets you try everything without a server.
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
    details: Object Explorer on the left, a T-SQL editor with GO batches above the results, and Results, Chart, JSON, Messages, Plan and Problems tabs below. Connect to SQL Server, Azure SQL or the SQLite sample.
    link: /guide/interface
    linkText: Tour the interface
  - icon: ⌨️
    title: Command palette and snippets
    details: Ctrl+Shift+P finds any command, tab, snippet, recent query or database object from one box. Ctrl+J inserts a template, and Tab moves through its placeholders.
    link: /editor/palette
    linkText: Find any command
  - icon: 💡
    title: Complete, format and find
    details: Names and columns as you type, Ctrl+Shift+F to lay out a script with the T-SQL parser, and Ctrl+F, Ctrl+H and Ctrl+G to find, replace and go to a line.
    link: /editor/
    linkText: Write SQL faster
  - icon: 🩺
    title: T-SQL analysis
    details: Eight rules underline problems while you type, such as = NULL or a function on a filtered column. An UPDATE or DELETE without WHERE asks before it runs.
    link: /editor/analysis
    linkText: Catch mistakes early
  - icon: 🧩
    title: Query parameters
    details: A script with undeclared @variables asks for their types and values, and sends them as parameters, never as SQL text.
    link: /run/parameters
    linkText: Bind values
  - icon: 🛡️
    title: Production guard
    details: Tag a connection as Development, Test or Production. On Production, anything that is not provably read-only waits for Run on Production, and an open transaction shows a badge.
    link: /run/production
    linkText: Protect Production
  - icon: ✏️
    title: Edit data in the grid
    details: Change cells, add and delete rows of a keyed table, then apply everything in one transaction. Each statement must change exactly one row, or nothing is applied.
    link: /run/edit-data
    linkText: Edit rows safely
  - icon: 📊
    title: Sort, filter and chart
    details: Sort and filter loaded rows, summarize a range, and draw bar, line, area, pie and scatter charts that follow the grid, without querying again.
    link: /run/charts
    linkText: Chart a result
  - icon: 📤
    title: Export all rows
    details: Write every row of a query to CSV, Excel or JSON, not only the rows in the grid. The export runs with the usual checks and the Production guard.
    link: /run/export
    linkText: Export a result
  - icon: 🧭
    title: Execution plans
    details: Estimated and actual plans with warnings such as implicit conversions and misestimates. Pin a plan as a baseline and compare a later one, operator by operator.
    link: /performance/plans
    linkText: Read a plan
  - icon: 📈
    title: Live Activity Monitor
    details: Sessions, blocking chains and top queries, refreshed while on screen. Ending a session names it first and asks again on Production.
    link: /explore/activity-monitor
    linkText: Watch the server
  - icon: ⚖️
    title: Compare schemas
    details: Compare two databases or schemas, read the diff of each object, and open a sync script that never runs on its own. Drops stay commented out.
    link: /explore/schema-compare
    linkText: Compare and sync
  - icon: ✨
    title: AI assistant
    details: Use Codex CLI, Claude Code, Ollama or the OpenAI and Claude APIs. Ctrl+K rewrites the selection as a diff, Explain with assistant reads an error, and Agent mode reads your database after you approve each task.
    link: /ai/
    linkText: Set up the assistant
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
- **Write SQL:** [the editor](/editor/), the [command palette](/editor/palette), [snippets](/editor/snippets), the [T-SQL analysis](/editor/analysis) and [Ask AI to edit](/editor/ask-ai).
- **Run SQL and work with results:** [executing scripts](/run/), [query parameters](/run/parameters), [results](/run/results), [charts](/run/charts), [editing data](/run/edit-data), [exporting every row](/run/export), [transactions](/run/transactions) and the [Production guard](/run/production).
- **Explore a database:** [Object Explorer](/explore/), [scripting objects](/explore/scripting), [reports](/explore/reports), the [Live Activity Monitor](/explore/activity-monitor) and [comparing schemas](/explore/schema-compare).
- **Make queries faster:** [execution plans](/performance/plans), [comparing plans](/performance/compare-plans), [I/O and time statistics](/performance/statistics) and [Explain with AI](/performance/explain).
- **Get help from AI:** [set up the assistant](/ai/), [Ask](/ai/ask), [Agent](/ai/agent), [explaining an error](/ai/explain-error) and [what the provider receives](/ai/privacy).
- **Learn by doing:** step-by-step [tutorials](/tutorials/), plus the [keyboard shortcuts](/reference/shortcuts) and [FAQ](/reference/faq).
