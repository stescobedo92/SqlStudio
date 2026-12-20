---
title: Environments
description: Tag saved connections as Development, Test or Production, from the connect form or Object Explorer, and see where the colored badges appear.
---

# Environments

An environment tag is a label you give a saved connection: **Development**, **Test** or **Production**. It puts a colored badge wherever that connection appears, so you always know which server you are about to change. **Production** also adds a confirmation before a script that might write runs. See [The Production guard](/run/production).

| Tag | Color | Effect |
| --- | --- | --- |
| **None** | No badge | Default. |
| **Development** | Green | Badges only. |
| **Test** | Amber | Badges only. |
| **Production** | Red | Badges, and SQL Studio asks before running a script that it cannot prove is read-only. |

## Tag a connection when you connect

1. Open the connection form with **Connect**.
2. Fill in the server and sign-in details.
3. In the **Environment** row, choose **None**, **Development**, **Test** or **Production**.
4. Choose **Connect**.

The tag is saved with the profile when the connection succeeds.

::: tip
The **Environment** row sits under the checkboxes and only appears when the form has room for it. If you don't see it, make the window taller, or tag the connection afterwards from Object Explorer.
:::

## Tag or change a saved connection

1. In Object Explorer, right-click the server.
2. Point to **Environment**.
3. Choose **None**, **Development**, **Test** or **Production**. A check mark shows the current tag.

![The Environment submenu on a server in Object Explorer, with None, Development, Test and Production](/screenshots/en/environment-menu.png)

The change applies at once and is saved in `connections.json`. **Environment** appears when you right-click the server or its **Databases** folder. It is not offered on a single database or object.

## Where the badges appear

![The status bar with a red PRODUCTION badge before the status text, a red line under the query tabs and a PRODUCTION pill on the server in Object Explorer](/screenshots/en/production-badge.png)

| Place | What you see |
| --- | --- |
| Status bar | A badge with the tag in capitals, such as **PRODUCTION**, at the left of the status bar for the selected connection |
| Object Explorer | A small colored pill with the tag at the end of the server row |
| Query tabs | A colored line under every tab of that connection |
| Production confirmation | The badge next to the server and database you are about to change |

## Which connections can be tagged

- Any saved SQL Server or Azure SQL connection.
- The local sample can't be tagged. It is never treated as Production.
- A tag is only a label. It never changes where SQL Studio stores a remembered password, and it doesn't change how SQL Studio connects.

In `connections.json`, a tagged profile has an `environment` field, for example `"environment": "production"`. Untagged profiles are written without the field, so files from earlier versions stay compatible.

## Recommended practice

- Tag every connection to a production server as **Production**, including read replicas you might connect to with a write-capable login.
- Use different colors for servers that have similar names, so that a glance at the status bar tells them apart.
- Combine the tag with a login that has only the permissions you need. The tag protects you from mistakes; permissions protect the data.

::: danger
A tag is a reminder, not a permission. Anyone who can sign in to the server with a write-capable login can still change data from another tool. See [The Production guard](/run/production) for exactly what SQL Studio checks.
:::

## Next steps

- [The Production guard](/run/production)
- [Transactions](/run/transactions)
- [Saved connections](/connect/saved-connections)
