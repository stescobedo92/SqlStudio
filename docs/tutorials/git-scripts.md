---
title: Version scripts with Git
description: An intermediate tutorial. Keep SQL scripts in a Git repository from SQL Studio. Initialize or clone a repository, save a tab into it, commit that file alone, connect origin, push and pull, and answer the trust prompt for a repository you did not create.
---

# Version scripts with Git

<Badge type="warning" text="Intermediate" /> · 20 minutes

SQL Studio has a small Git panel built for SQL scripts: it lists the `.sql` files of a repository with their status, commits the script of the current tab, and pulls and pushes the current branch. Git itself does the work, with your own identity and credential helper. In this tutorial you create a repository, commit a script, connect a remote, push and pull, and see why SQL Studio asks before it uses a repository someone else prepared.

| | |
| --- | --- |
| **You need** | [Git](https://git-scm.com/) installed and on your `PATH`, with `user.name`, `user.email` and a credential helper configured. For pushing, an empty repository on a Git host that you can reach over HTTPS. |
| **You will have** | A repository with a versioned SQL script, and a safe routine for opening repositories from other people. |
| **Engine** | Any connection. Git works with files, not with the database. |

::: info What SQL Studio runs
Every action runs the `git` program in the repository folder, with fixed arguments and without a shell. Git owns authentication: SQL Studio never asks for a password and never puts credentials in a URL. Git operations time out after 180 seconds.
:::

## Step 1: Open the Git panel

Click **Select Repository** in the status bar, or choose **View → Git repository**. The right side panel switches to **Git repository**.

Without a repository, the panel offers **Open repository**, **Clone…** and **Create Git repository…**, with the hint **Open a trusted folder with SQL files.** The same actions are in the **Git** menu.

## Step 2a: Create a new repository

1. Click **Create Git repository…** (or **Git → Create Git Repository…**).
2. The dialog says **Choose a folder to initialize with git init.** Click **Choose** and pick an empty folder, for example `sql-scripts` in your documents.

**You should see** the folder name in bold, the current branch under it, three buttons, **Commit tab**, **Pull** and **Push**, and **SQL files · 0**. The status bar now shows `sql-scripts · <branch>` instead of **Select Repository**.

![The Git panel with a repository, its branch, the Commit tab, Pull and Push buttons and the SQL files list](/screenshots/en/git-panel.png)

A repository that SQL Studio creates here holds nothing from a third party, so it never asks whether to trust it.

## Step 2b: Or clone an existing repository

1. Click **Clone…** (or **Git → Clone Repository…**).
2. Enter an HTTPS URL such as `https://github.com/<owner>/<repository>.git` in **HTTPS URL**. The dialog notes: **Choose a parent folder next. Git handles sign-in.**
3. Click **Next** and choose the **parent** folder. Git clones into a new subfolder named after the repository.

The URL must start with `https://` and contain no user name, password, query or fragment. The destination subfolder must not exist yet. A repository you clone here needs no trust question either.

## Step 3: Save a tab into the repository

1. Open a new query tab and write a script you want to keep, for example the report from [Build a report on the sample](/tutorials/sample-report):

   ```sql
   SELECT City,
          COUNT(*)             AS Orders,
          ROUND(SUM(Total), 2) AS Revenue
   FROM Sales
   WHERE Status = 'Delivered'
   GROUP BY City
   ORDER BY Revenue DESC, City;
   ```

2. Press **Ctrl+S** (**File → Save as…**). While a repository is open, the save dialog starts in its folder. Save the file as `reports/revenue-by-city.sql` (create the `reports` folder in the dialog if you like).

**You should see** **File saved** in the status bar, the tab renamed to `revenue-by-city.sql`, and the file in **SQL files** with the status `??`: Git does not track it yet. Click the refresh icon at the top of the panel if the list did not update.

## Step 4: Commit the tab

Click **Commit tab** (**Git → Commit current script…**). The dialog **Commit current script** shows the file path and asks for a **Message**: *Commit just the saved SQL file shown below.*

Type `Add revenue by city report` and click **Commit**.

SQL Studio runs `git add -- <file>` followed by `git commit --only -m <message> -- <file>`. Only this file is committed, even if other files in the repository have changes or are staged.

**You should see** **Repository updated** at the bottom of the panel and the file without a status code in the list. Files with changes are listed first, so committed files move down.

::: warning Save before you commit
**Commit tab** commits the file on disk. If the tab has unsaved edits or was never saved, SQL Studio says **Save this tab in the repository first.** and opens nothing. A file outside the repository, or one whose name does not end in `.sql`, is refused.
:::

## Step 5: Connect a remote named origin

If you cloned the repository, `origin` already exists: skip to step 6.

1. Create an empty repository on your Git host.
2. Choose **Git → Connect remote…**. The dialog **Connect remote** says: *Add origin to this repository. Existing remotes are preserved.*
3. Paste the HTTPS URL and click **Connect**.

SQL Studio runs `git remote add origin <url>`. The same URL rules as for cloning apply.

## Step 6: Push

Click **Push**. The dialog **Git push** says *Push the current branch and its commits to origin.* and names the destination as `<branch> → <host>`, without any credentials. When `origin` pushes to more than one URL, it lists them all, starting with the count, for example `2 destinations: …`.

Click **Push**. SQL Studio runs `git push --set-upstream origin HEAD`. Your credential helper may ask you to sign in.

**You should see** **Repository updated**. If Git fails, the panel shows Git's message, or **Git push failed. Check credentials, permissions and remote.** when the message could contain a URL or an account name.

::: tip A remote named origin is required
**Push** needs a remote called `origin`. Without it, SQL Studio says **Add a remote named origin.** rather than letting Git treat the word `origin` as a folder path.
:::

## Step 7: Pull

When someone else pushes changes, click **Pull**. The dialog **Git pull** reads *Update local files by fast-forward only. Reopen old tabs.* and names where the commits come from.

SQL Studio runs `git pull --ff-only`. If your branch and the remote have diverged, Git refuses and nothing changes: resolve it with your usual Git tools.

Tabs that were already open keep the text they had. **Reopen scripts after pulling** to see the new version: click the file in **SQL files**.

## Step 8: Open a repository someone else prepared

A repository can tell Git to run programs through its own settings and hooks, for example a pre-commit hook or a `core.hooksPath`. Opening such a folder with tools that call Git can run those programs. SQL Studio looks before Git uses the repository.

Try it with a harmless example. In a terminal:

```sh
git init trust-demo
cd trust-demo
git config --local core.hooksPath .githooks
```

Then click **Open repository** in SQL Studio and choose the `trust-demo` folder.

**You should see** the dialog **Trust this repository?**: *Its Git settings or hooks can run programs on this computer.*, followed by what SQL Studio found, here `core.hookspath`. Long lists show the first findings and a count such as `+3`.

![The Trust this repository? dialog listing a repository setting that can run programs](/screenshots/en/git-trust.png)

| Your choice | What happens |
| --- | --- |
| **Cancel** | Git does nothing with the repository. The panel says **Repository left untouched.** |
| **Trust** | SQL Studio opens the repository and remembers the answer until you quit. |

SQL Studio also asks when the repository is a partial clone, and when its `origin` pushes to a folder on this computer (shown as `remote origin (local)`), because pushing there would run that repository's hooks.

::: danger Trust only sources you know
Choose **Trust** only for a repository whose origin you know, such as your team's own. While reading a repository, SQL Studio never enters submodules, never downloads missing objects and does not start the file-system monitor. Those protections end where Git runs the repository's own programs, which is exactly what **Trust** allows.
:::

Delete the `trust-demo` folder when you are done.

## Git menu at a glance

| Item | Action |
| --- | --- |
| **Select Repository…** | Open a folder that contains a repository |
| **Clone Repository…** | Clone an HTTPS URL into a parent folder |
| **Create Git Repository…** | Run `git init` in a folder |
| **SQL files** | Show or hide the Git panel |
| **Connect remote…** | Add `origin` |
| **Refresh status** | Read the branch and file status again |
| **Commit current script…** | Commit the saved file of the current tab alone |
| **Pull (fast-forward)…** | `git pull --ff-only` |
| **Push…** | Push the current branch to `origin` |
| **Close repository** | Close the repository in SQL Studio. The folder is untouched. |

## Common mistakes

| Symptom | Cause and fix |
| --- | --- |
| **Install Git and make it available on PATH.** | SQL Studio could not start `git`. Install it and restart SQL Studio. |
| **Use an HTTPS clone URL.** or **Use an HTTPS URL without credentials.** | SSH URLs and URLs with a user name or token are refused. Use a plain `https://` URL and let your credential helper sign in. |
| **Destination already exists.** | The parent folder already has a subfolder with the repository's name. Choose another parent folder. |
| A committed file still shows changes | The tab had unsaved edits after the commit. Save again and commit. |
| Push asked for nothing and failed | SQL Studio runs Git without a terminal, so Git cannot ask for a user name or password there. Configure a credential helper, sign in once from a terminal, then push again. |
| The file list shows only `.sql` files | By design. The panel lists SQL files tracked or untracked in the repository, respecting `.gitignore`. |

## Next steps

- [Work with Git](/git) is the reference for the panel and the trust rules.
- [Security and privacy](/security) explains what SQL Studio runs on your computer.
