---
title: Set up the AI assistant
description: Connect SQL Studio's AI chat to ChatGPT through the Codex CLI, Claude through Claude Code, a local Ollama model, or the OpenAI and Claude APIs, and choose and switch models.
---

# Set up the AI assistant

SQL Studio has an AI chat in a side panel. It can explain SQL, write queries, inspect your schema and, after you approve a task, run read-only queries for you. You choose who answers: your own ChatGPT or Claude subscription through the vendor's official client, a local model in Ollama, or a pay-as-you-go API.

This page covers setup. To use the chat, see [Ask mode](/ai/ask) and [Agent tasks](/ai/agent). For what each provider receives, see [Privacy](/ai/privacy).

**Prerequisites**

- SQL Studio running. A database connection is optional for questions, and required for database tasks.
- One of the providers below.

## Open the AI chat

Click **AI Chat** in the toolbar, or choose **View → AI chat**. The panel opens on the right. Drag its left edge to resize it, and close it with **×**.

Each query tab has its own conversation. Switching tabs switches conversations, and a task in one tab never answers in another.

The top of the panel has:

| Control | What it does |
| --- | --- |
| Provider menu | **ChatGPT**, **Claude**, **Ollama · local**, **OpenAI · API** or **Claude · API**. |
| Model menu | The model for the next message. Hidden while ChatGPT or Claude is signed out. |
| Status line | **Signed in**, **Local model** or **API access**. ChatGPT and Claude add a refresh button that checks the session again. |
| **Settings** | The model ID and, for the API providers, a key. |
| **History**, **+** | Saved conversations, and a new chat. See [Privacy](/ai/privacy#the-encrypted-chat-history). |

Below the message box, a small line names where requests go: **ChatGPT · Codex CLI**, **Claude Code**, **127.0.0.1 · Ollama**, **api.openai.com** or **api.anthropic.com**.

## Choose a provider

| Provider | How it connects | Billing | Needs |
| --- | --- | --- | --- |
| **ChatGPT** | The official Codex CLI on this computer, signed in with ChatGPT | Your ChatGPT plan | Codex CLI |
| **Claude** | The official Claude Code client on this computer, signed in with your Claude account | Your Claude plan | Claude Code |
| **Ollama · local** | An Ollama server at `127.0.0.1:11434` | None | Ollama and a downloaded model |
| **OpenAI · API** | `https://api.openai.com/v1/chat/completions` | Your OpenAI API account | An API key |
| **Claude · API** | `https://api.anthropic.com/v1/messages` | Your Anthropic API account | An API key |

SQL Studio never switches providers or billing on its own. If a subscription session expires, it asks you to sign in again. It never falls back to an API key.

## ChatGPT through the Codex CLI

1. Install the [Codex CLI](https://developers.openai.com/codex/cli/).
2. In SQL Studio, choose **ChatGPT** in the provider menu.
3. The panel shows **Use your subscription**. Click **Sign in with ChatGPT**. The panel shows **Finish in your browser** while the Codex CLI opens your browser.
4. Complete the sign-in in the browser and return. When the panel shows **Signed in**, choose a model.

You can also sign in from a terminal with `codex login`, choosing ChatGPT, and then click **Refresh** in the panel.

![Signing in through the official client in the AI chat panel](/screenshots/en/ai-sign-in.png)

## Claude through Claude Code

1. Install [Claude Code](https://code.claude.com/docs/en/setup).
2. Choose **Claude** in the provider menu.
3. Click **Sign in with Claude Code** and finish in your browser, or run `claude auth login --claudeai` in a terminal and then click **Refresh**.
4. When the panel shows **Signed in**, choose a model.

### How SQL Studio uses the official clients

- **The client owns your login.** SQL Studio never reads the clients' credential files, tokens or account details. It asks the client for its sign-in status before each message.
- **Only subscription sign-ins count.** SQL Studio accepts the Codex CLI when it reports a ChatGPT login, and Claude Code when it reports a Claude account login with Anthropic as the provider. A client signed in with an API key, or Claude Code configured for another cloud provider, shows as signed out.
- **The client runs with its tools off.** For each message, SQL Studio starts the client in a new temporary folder, with its shell, file tools, web search, plugins and hooks disabled, and without your `OPENAI_*` or `ANTHROPIC_*` environment variables, so no API key is billed by accident. The client only returns text.
- **Time limits.** A message can take up to 3 minutes. Signing in can take up to 5 minutes before SQL Studio stops waiting.

Your plan must include access to the client and the model. Your plan's usage limits apply, and every message, including the steps of an agent task, can count toward them.

### Sign-in states

| The panel shows | Meaning | What to do |
| --- | --- | --- |
| **Use your subscription** | The client is installed but signed out. | **Sign in with ChatGPT** or **Sign in with Claude Code**. |
| **Official client required** | SQL Studio cannot find the client. | Install it, then click **Refresh**. **Installation guide** opens the vendor's page. |
| **Checking your session…** | SQL Studio is asking the client. | Wait. |
| **Finish in your browser** | A sign-in is in progress. | Complete it in the browser, or click **Cancel**. |
| **Check the official client** | The client returned an error. | Run the command shown (`codex login` or `claude auth login --claudeai`) in a terminal. |

SQL Studio looks for the client on your `PATH` and in common install folders such as `~/.local/bin` and, on macOS and Linux, `/usr/local/bin` and `/opt/homebrew/bin`.

## Ollama on this computer

1. Install [Ollama](https://ollama.com/) and download a model, for example `ollama pull llama3.2`.
2. Make sure Ollama is listening on `127.0.0.1:11434`.
3. In SQL Studio, choose **Ollama · local**.
4. Open **Settings** and enter the name of an installed model in **Model ID** (the hint says *Use an installed model on port 11434.*). The default is `llama3.2`.

SQL Studio sends Ollama requests to `http://127.0.0.1:11434/v1/chat/completions`, without a key and without any proxy. Nothing leaves your computer.

::: danger Shared computers
SQL Studio sends Ollama requests to whatever process listens on port 11434, and it cannot tell Ollama from another program. On a computer you share, start Ollama under your own account before you choose it. A different process on that port would receive your prompts and schema, and its replies would direct the agent's reads.
:::

## OpenAI API and Claude API

Choose **OpenAI · API** or **Claude · API** when you want separate API billing.

1. Choose the provider.
2. Open **Settings**. The dialog shows the environment variable it can use: `OPENAI_API_KEY` or `ANTHROPIC_API_KEY`.
3. Enter a **Model ID**. The defaults are `gpt-5-mini` for OpenAI and `claude-sonnet-4-6` for Claude. Choose a model that supports Chat Completions (OpenAI) or the Messages API (Claude).
4. Either type a key in **API key (or use environment variable)**, or leave it empty and set the variable before you start SQL Studio.
5. Choose **Save**.

::: tip Session keys
A key typed in **Settings** is kept in memory until you quit (*Keys entered here are held in memory until exit.*). It is never written to disk. To avoid typing it each time, set the environment variable before you launch SQL Studio.
:::

Requests to OpenAI ask the API not to store them (`store: false`). Each request has a 2-minute limit. If the API refuses a request, the chat shows the provider and the HTTP status with *Check the model, key and quota.*, and SQL Studio removes the key from any error text.

## Choose and switch models

The model menu offers presets for each provider and **Custom model…**, which opens **Settings**:

| Provider | Default |
| --- | --- |
| ChatGPT, Claude | `auto`, shown as **Auto · plan default**: the client's default model for your plan |
| Ollama · local | `llama3.2` |
| OpenAI · API | `gpt-5-mini` |
| Claude · API | `claude-sonnet-4-6` |

A model ID can have up to 128 characters, without spaces. For ChatGPT and Claude it must start with a letter or digit and use only letters, digits, dots, hyphens and underscores. Which models work depends on your client, plan or account.

- **Switch models** between messages. The model applies to the next message, and the menu is locked while a request or task runs, so each task keeps its model until it finishes.
- **Switch providers** in the provider menu. This starts a fresh conversation in the current tab. Your typed message and any attached plan stay in the box.

## Troubleshooting

| Problem | What to do |
| --- | --- |
| **Official client required** after installing | Restart SQL Studio so it sees the new `PATH`, or install the client in a standard location, then click **Refresh**. |
| Signed in in the terminal but not in SQL Studio | Click **Refresh**. Make sure the client is signed in with ChatGPT or your Claude account, not with an API key. |
| *Check sign-in, model and limits in the official client. No API key was used.* | The client failed. Check the model name and your plan's limits in the client itself. |
| `HTTP 401` or `HTTP 403` | Usually the API key is wrong or lacks access. |
| `HTTP 404` or `HTTP 400` | Usually the model ID is wrong or not available to your account. |
| `HTTP 429` | Usually a rate limit or an exhausted quota. |
| *Set an API key in Settings or define …* | No key in **Settings** and no environment variable. |
| Ollama does not answer | Check that Ollama runs on `127.0.0.1:11434` and that the model is installed. |
| **Enter a valid model ID.** | Remove spaces and keep the ID under 128 characters. |

## Next steps

- Ask questions and run reviewed SQL in [Ask mode](/ai/ask).
- Let the assistant query your database in [Agent tasks](/ai/agent).
- Ask why a run failed with [Explain an error](/ai/explain-error).
- Rewrite SQL in the editor with [Ask AI to edit](/editor/ask-ai) (**Ctrl+K**), which uses the same provider and model.
- Read [Privacy](/ai/privacy) before you share results.
