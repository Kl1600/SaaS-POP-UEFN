# Get started with POP Forge

This page takes you from installing POP Forge to the first task your AI completes in UEFN. Allow about twenty minutes.

POP Forge is the Windows app where you work: your map, its tasks, your AI and the link to UEFN. The [pop-uefn.com](https://pop-uefn.com) website handles your account, subscription, downloads and this documentation.

| Plan | Price | Includes |
|---|---|---|
| Free | €0 | all of POP Forge on one map, no time limit and no card |
| Forge Pro | €24.99 per month | unlimited maps, Analysis and the Discover tab |

During the beta, every account gets unlimited maps without paying. To have your map built in UEFN, you need your own AI (Claude Code, Codex, Cursor or Gemini) with your own subscription, which is not included in POP.

## 1. Install POP Forge

1. On [pop-uefn.com](https://pop-uefn.com), click **Install POP Forge** and create your account.
2. Download POP Forge from your space, install it and open it.
3. Log in with your POP account.

POP Forge updates itself when a new version comes out.

## 2. Open or create a map

When it opens, POP Forge asks what you want to do:

- **Open a map**: pick one of your maps.
- **New map**: give it a name; it is created and opened.

Three tabs always stay at the top:

| Tab | What it holds |
|---|---|
| **Studio** | the studio room and your agents: this is where you start them and talk to them |
| **My map** | the release date, milestones and tasks to do |
| **Documents** | the map's documentation |

Each task you open is added as a tab next to them, like in a browser. The profile menu (your initial, top right) has **Full interface** to see every POP screen, and **Settings**.

## 3. Link the map to its UEFN project

Until the map is linked, the Studio shows **This map is not linked to UEFN**.

1. In UEFN, open your project. In the project settings, turn on **UEFN MCP Toolsets** and **Enable Project Python Scripts**, then restart UEFN.
2. Check that UEFN's MCP server is running: **Edit → Editor Preferences → Agentic Workflows → Model Context Protocol → Start Server**.
3. In POP Forge, click **Link** and choose the project: POP Forge suggests the one open in UEFN and those in your Documents (**Browse…** for another folder).

Keep POP Forge open while your AI works. The badge at the top right shows the state of the link with UEFN. If in doubt: **Settings → Diagnostics** (details in [Install and link POP Forge](/docs/en/forge)).

> Test on a copy of your project first. Every action the AI takes in UEFN is logged and can be undone from the log.

## 4. Start an agent

An agent is your AI, launched by POP Forge on this map.

1. **Studio** tab → **+ Agent**, then pick the AI: Claude, Codex, Cursor or Gemini.
2. If it isn't installed or connected yet, POP Forge offers to install it, then opens a window where you log in to your account for that AI. POP Forge never sees your credentials.
3. The agent appears in the room as “Claude · agent 1” (or your AI's name).

Prefer an AI opened elsewhere (Claude in the browser, VS Code…)? Follow [Connect an AI](/docs/en/connecter-une-ia): it also shows up in the Studio from its first call.

## 5. Give it a first task

Without a task, the agent suggests one: **Shall I take task #12 “…”?**

- **Yes**: it takes it.
- **Assign a task…**: pick another one.
- **Give feedback**: describe what you want; the agent turns it into tasks on the map, without starting them.

While it works, its name shows the current task (“Claude · agent 1 · #12”) and the label under its icon says what it is doing. When it asks you a question or needs permission, a bubble appears above it: answer with its buttons.

## 6. Follow and steer the agent

Click the agent's icon to open its conversation: you see what it does and can write to it. At the top of the conversation:

| Setting | Effect |
|---|---|
| **Ask** / **Auto mode** | Claude asks before changing a file or running a command, or does it on its own and only asks about what looks risky |
| **One session per task** / **Keep the session** | each task starts a fresh conversation (fewer tokens), or continues the current one |
| **New session** | the agent starts over with a fresh conversation, without being cut off |
| **Acts** / **Read only** / **Cut off** | the agent changes the map, only reads it, or can do nothing until you set it back to **Acts** |

At the bottom, **Session** shows the tokens used by the conversation, and **Task #12** those of the current task.

## 7. When the task is done

A UEFN task ends with a **Lore check-in** made by the agent: the task then switches to done on its own. The agent shows **Task #12 “…” done.**, with three choices:

- **Take the next task**;
- **Keep talking**;
- **Stop the agent**.

To keep several agents going without clicking each time, turn on **Auto work** in the Studio and choose how many agents work at once.

## 8. Working as a studio

Solo, your maps are in “My maps (solo)” in the map picker. As a team, create a studio from the picker, then invite your teammates (the invitation link is valid for 7 days). Each member installs POP Forge on their own PC: one member's actions never reach another member's UEFN.

| Role | What they can do |
|---|---|
| Owner | everything, including payouts |
| Admin | members, integrations, earnings |
| Member | pages, boards, tasks, planning |
| Freelancer | their tasks, pages and boards |
| Guest | read only and comments |

## Having a problem?

- Profile menu → **Report a problem**: describe what happened and attach a screenshot; the team gets it directly.
- [Troubleshooting](/docs/en/depannage) for the most common cases.
