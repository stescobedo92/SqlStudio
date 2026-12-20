---
title: Work with Git
description: Open, clone or initialize a Git repository, connect an origin, commit the current script, pull by fast-forward and push, and understand when SQL Studio asks you to trust a repository.
---

# Work with Git

SQL Studio can keep your SQL scripts in a Git repository. The Git panel lists the repository's `.sql` files with their status, opens them in tabs and commits the script you are editing. **Pull** and **Push** keep it in sync with a remote named `origin`. Before Git touches a repository that could run programs of its own, SQL Studio tells you what it found and asks.

**Prerequisites**

- [Git](https://git-scm.com/) installed and available on your `PATH`.
- Your Git identity configured once:

  ```sh
  git config --global user.name "Your Name"
  git config --global user.email "you@example.com"
  ```

- A credential helper for HTTPS remotes, such as Git Credential Manager. SQL Studio never shows a terminal prompt for Git: Git must find your credentials on its own.

## Open the Git panel

Use any of these:

- **Select Repository** at the right of the status bar. Once a repository is open, it shows the folder name and branch instead.
- The **Git** menu.
- **View → Git repository**.

![The Git panel with a repository, its branch, the action buttons and the SQL files](/screenshots/en/git-panel.png)

| Part of the panel | What it does |
| --- | --- |
| **Open repository** | Choose a folder with an existing repository. |
| **Clone…** | Clone an HTTPS repository into a folder you choose. |
| **Create Git repository…** | Shown when no repository is open: run `git init` in a folder. |
| Refresh icon | Reads the status again (also **Git → Refresh status**). |
| Repository name and branch | The folder name and the current branch (`HEAD` when detached). |
| **Commit tab**, **Pull**, **Push** | Commit the current script, update by fast-forward, publish commits. |
| **SQL files · N** | The `.sql` files in the repository, changed files first, each with its Git status code such as `M` or `??`. |
| Notice line | Progress (**Working…**), **Repository updated**, or an error. |

## Select, clone or create a repository

### Open an existing repository

1. Click **Open repository** (or **Git → Select Repository…**).
2. Choose the repository folder, or any folder inside it. SQL Studio opens the repository's top folder.
3. If the repository defines programs Git could run, SQL Studio asks first (see [The trust prompt](#the-trust-prompt)).
4. The panel lists the `.sql` files: tracked ones and untracked ones that `.gitignore` does not exclude.

Click a file to open it in a new tab. SQL Studio opens regular files inside the repository up to 4 MiB.

### Clone an HTTPS repository

1. Click **Clone…** (or **Git → Clone Repository…**).
2. In **Clone repository**, paste the **HTTPS URL**, for example `https://github.com/stescobedo92/SqlStudio.git`, and click **Next**.
3. Choose the parent folder. SQL Studio clones into a new subfolder named after the repository (here `SqlStudio`).

The URL must start with `https://` and must not contain credentials, query strings or fragments (*Use an HTTPS URL without credentials.*). The subfolder must not exist yet (*Destination already exists.*). Git handles sign-in through your credential helper.

### Initialize a new repository

1. Choose **Git → Create Git Repository…**, or **Create Git repository…** in the panel.
2. Click **Choose** and pick a folder. SQL Studio runs `git init` there.

### Connect an origin

A new repository has no remote. To push it:

1. Choose **Git → Connect remote…**.
2. Paste the **HTTPS URL** of an empty remote repository and click **Connect**.

SQL Studio runs `git remote add origin ‹URL›`. Existing remotes are kept (*Add origin to this repository. Existing remotes are preserved.*). If a remote named `origin` already exists, Git refuses.

Repositories you clone or create from SQL Studio need no trust question: nothing from a third party is in them yet.

## The trust prompt

A Git repository can carry settings and hooks that make Git run programs: a hook script on commit, a filter on checkout, a custom diff tool, a command for file monitoring, and so on. If you open a repository someone else prepared, those programs would run with your account. SQL Studio therefore looks before Git uses a repository it did not create.

### What triggers it

SQL Studio reads the repository's local settings and lists its hooks folder, which runs nothing. It asks when it finds any of these:

| Finding | Examples |
| --- | --- |
| A local setting outside a short list of descriptive ones | `core.hooksPath`, `core.fsmonitor`, `core.sshCommand`, `filter.*`, `diff.*`, `alias.*`, `include.path`, `credential.*`, `gc.recentObjectsHook` |
| A hook | Any file in the hooks folder that does not end in `.sample`, such as `hooks/pre-commit` |
| A partial clone | `remote.origin.promisor`, `remote.origin.partialclonefilter` or `extensions.partialclone`. In a partial clone, Git would download missing objects from a server the repository chose. |
| An `origin` that pushes to this computer | A push URL that is a folder path, a `file://` URL or a transport helper. A push into a repository on disk runs that repository's hooks. Shown as `remote origin (local)`. |

Ordinary settings such as `core.autocrlf`, `user.name`, `remote.origin.url` and `branch.*` do not trigger the question.

### Answer it

![The Trust this repository? dialog naming the settings and hooks it found](/screenshots/en/git-trust.png)

**Trust this repository?** says *Its Git settings or hooks can run programs on this computer.* and names the first findings in red, with `+N` when there are more.

- **Trust** lets Git use the repository and continues the operation you started. Choose it only for a source you know.
- **Cancel** stops. The panel says **Repository left untouched.**

Until you answer, Git runs nothing from that repository. If another dialog is open when the question comes up, SQL Studio does not cover it: the panel says **This repository needs your review. Try again.**

::: info How long trust lasts
Trust lasts until you quit SQL Studio. The next time you start it, the same repository is reviewed again.
:::

To see the findings yourself, run in the repository:

```sh
git config --local --list --name-only
```

## Commit the current script

**Commit tab** commits the file of the current tab, and only that file.

1. Open a `.sql` file from the panel, or save a tab into the repository folder with **File → Save as…** (**Ctrl+S**).
2. Save your latest edits. A tab with unsaved changes cannot be committed (*Save this tab in the repository first.*).
3. Click **Commit tab** (or **Git → Commit current script…**). The dialog shows the file path and *Commit just the saved SQL file shown below.*
4. Type a **Message** and click **Commit**.

SQL Studio runs `git add -- ‹file›` and then `git commit --only -m ‹message› -- ‹file›`. Other changes, even staged ones, stay out of the commit. The file must end in `.sql` and sit inside the open repository. The commit uses your configured Git identity and runs the repository's own hooks, which is one reason for the trust prompt.

## Pull (fast-forward)

1. Click **Pull** (or **Git → Pull (fast-forward)…**).
2. **Git pull** shows *Update local files by fast-forward only. Reopen old tabs.* and the branch with the host it pulls from, for example `main → github.com`.
3. Click **Pull**.

SQL Studio runs `git pull --ff-only`. If your branch and the remote have diverged, Git refuses rather than merge: resolve it outside SQL Studio. Open tabs keep the text they had. Reopen a script from the panel to see the version now on disk.

## Push

1. Click **Push** (or **Git → Push…**).
2. **Git push** shows *Push the current branch and its commits to origin.* and where they go.
3. Click **Push**.

SQL Studio runs `git push --set-upstream origin HEAD`. It needs a remote named `origin` (*Add a remote named origin.*).

The dialogs name destinations by host only, without the scheme, a user name or a password. When `origin` has more than one push URL, **Push** lists all of them with their count first, for example `main → 2 destinations: github.com + git.example.com`, because Git pushes to every one.

## What SQL Studio never does with Git

- **It never enters submodules.** Status, pull and push run with submodule recursion off, because the trust review covers only the top repository, never the settings and hooks of a nested one.
- **It never downloads while looking.** Reading status and file lists never fetches missing objects and never starts file-monitor programs, even in a trusted repository.
- **It never treats a folder that merely looks like a bare repository as one.**
- **It never asks for or stores Git credentials**, and never puts them in URLs. If a Git error message contains a URL or an `@`, SQL Studio replaces it with *Git ‹command› failed. Check credentials, permissions and remote.*
- **It never waits forever.** Each Git command stops after 180 seconds (*Git timed out. Check the repository status.*).

## A complete example

1. **Create** a folder for your scripts and choose **Git → Create Git Repository…** on it.
2. **Write** a script in a new tab:

   ```sql
   -- Monthly revenue per city
   SELECT City, ROUND(SUM(Total), 2) AS Revenue
   FROM Sales
   GROUP BY City
   ORDER BY Revenue DESC;
   ```

3. **Save** it into the repository folder as `revenue-by-city.sql` (**Ctrl+S**). It appears in the panel with status `??`.
4. **Commit** it with **Commit tab** and the message `Add revenue by city`.
5. **Connect** an empty HTTPS remote with **Git → Connect remote…**.
6. **Push** with **Push**. The dialog shows `main → github.com` (or your host).
7. Later, on another computer, **clone** the repository with **Clone…**, open the script from the panel and **Pull** to get new commits.

## Troubleshooting

| Message or problem | What to do |
| --- | --- |
| *Install Git and make it available on PATH.* | Install Git, then restart SQL Studio. |
| *Use an HTTPS clone URL.* / *Use an HTTPS URL without credentials.* | Use an `https://` URL without a user name, token, `?` or `#`. |
| *Git push failed. Check credentials, permissions and remote.* | Git could not authenticate or was refused. Check your credential helper and your access to the remote. |
| *Save this tab in the repository first.* | Save the tab, inside the repository folder, before committing. |
| *Select a SQL file.* | Only `.sql` files can be committed from SQL Studio. |
| *Enter a commit message.* | Type a message. |
| *Add a remote named origin.* | Use **Connect remote…**. |
| Pull fails with a non-fast-forward error | The branches diverged. Merge or rebase outside SQL Studio. |
| A file changed on disk but the tab shows old text | Tabs do not reload. Reopen the file from the panel. |
| The trust question appears every time | Trust lasts until you quit. Remove the repository settings or hooks you do not need. |

## Next steps

- Follow the [Version scripts with Git](/tutorials/git-scripts) tutorial.
- Read the full [security and privacy model](/security#git-trust).
- [Script objects](/explore/scripting) from Object Explorer into files.
