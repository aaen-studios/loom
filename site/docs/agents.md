# Agents and keys

Loom doesn't run models itself. Each agent runs on an agent program that speaks the [Agent Client Protocol](https://agentclientprotocol.com) (ACP). The program runs the model and its own tools; loom runs everything around it: conversations, memory, routines, approvals and your devices.

## Adding an agent program

In the app, open **Brains** in Settings. It lists what's installed and the [ACP Registry](https://agentclientprotocol.com/get-started/registry)'s agents. **Install** downloads a build for the instance's machine and checks it against the registry, or runs the agent with `npx` or `uvx` when it has no build. Installing one again updates it. Only the owner installs programs.

When a brain installed from the registry has a newer version, the server's owners and admins see it: **Brains** in Settings has a count beside it, the brain says its version and the new one with **Update**, and the page has **Update all**. It shows under **Updates** beside Settings too, with the servers. An update keeps the brain's settings, and waits while one of its agents is answering. A brain added by hand, or changed by hand since it was installed, stays at the version it has.

On a server you can also add a program by hand:

```sh
sudo -u loom loom acp add claude npx -y @agentclientprotocol/claude-agent-acp --data /var/lib/loom
```

| You want | Install |
|---|---|
| Claude | Claude Agent, with an Anthropic API key |
| OpenAI's models | Codex, with an OpenAI API key |
| OpenRouter, Ollama, LM Studio, DeepSeek, Groq, Mistral and others | OpenCode or goose |
| Gemini | Gemini CLI |

## Keys

A program's settings are the environment variables it starts with: an API key, a model, a provider. Set them on the **Brains** page:

- Claude Agent: `ANTHROPIC_API_KEY`
- Codex: `OPENAI_API_KEY`

Loom keeps them sealed with the instance's `secret.key`, never shows their values again, and gives them only to the program's process. Loom never signs in to anything for an agent: a program uses the key you give it, or whatever sign-in it already has on that machine.

## Making an agent

Choose the **+** above the sidebar's list or below the rail's agents, then **New agent**. **Pick a brain** lists installed programs and their sign-in status. Pick one, sign in or choose an account if needed, then name the agent. The owner can also install another program from **More brains**.

An agent has instructions, a permission mode (how often it asks first), and the MCP servers and skills it gets. Agents can change their own instructions, and you can go back to an earlier version.

Click the agent's name above the chat, then **Edit agent**. Choose a colour and a shape. **Automatic** picks a Loop from the name. Pick one of the 15 characters to keep it through a rename, choose a strand or draw one. Switching shapes keeps your drawing. If your agent now has an automatic face, click its saved drawing to use it again. If an older server cannot save a character, **Profile** shows which face is saved on this computer only.

- **Profile**: name, instructions, versions and **Role**, the line group chats use to pick an agent. Close the editor and your changes stay in a draft until you quit Loom, even if you edit another agent. **Save** applies your edits. **Cancel** drops them. The other tabs apply changes as you make them.
- **Brain**: model, effort, backup program, what happens when you write while it answers, worker limits, suggestions and **This chat**, including **Start fresh**.
- **Permissions**: when to ask before acting, Code Mode, seclusion, isolation, computer and network. Open **Manage computer** to reset or remove it.
- **Memories**, **Skills** and **Files**: what the agent knows, including tables and folders under Files.
- **Connections**: secrets and MCP servers. Find this and the remaining tabs under **More** or, in a narrow window, the current tab's menu.
- **Routines** and **Activity**: scheduled work, usage and what the agent follows.

## Agent defaults

The **Defaults** page, under Agents in Settings, sets what every agent of yours follows unless it sets its own:

- **Brain**: the program a new agent runs on.
- **Backup program**: what takes a turn over when an agent's own program runs out of usage or doesn't start ([In the chat](chat.md#a-backup-program)).
- **Permission**: Asks first, Asks when it's risky, or Doesn't ask, for agents without a mode of their own. It's Asks first until you change it.
- **A message while it answers**: waits its turn, or steers at once.
- **Offer to report loom bugs**: whether agents offer a report when they hit a bug in loom itself ([Reporting a bug](reporting-bugs.md)). On until you turn it off.
- **Model and effort** for each program, for agents that don't pick their own. A program's models show here once an agent on it has started.
- **Group chats**: the program that picks who answers in a group chat, Claude unless you pick another, and its model, Claude Haiku 5.5 to begin with ([In the chat](chat.md#group-chats)).
- **Computer**: the system new agents' computers are made on, and **Screen**, the size of every agent's computer screen and browser page: 1280 × 720, 1600 × 900, or 1920 × 1080 to begin with. A new size remakes each computer the next time it's used, with its files kept.
- **Instructions**: what every agent follows, told to each beside About you, under their own heading. Choose **Save** to keep them.

The defaults are live: change one and every agent that follows it changes too. To follow a default again, pick the option marked **default** or click **Use default**. For the daily token limit, clear the field and click **Set**.

Agents made before the defaults keep the permission mode they were made with until you set them to follow. They're kept on the instance, so all your devices have them. An agent can read them, but changing them asks you first.

## MCP servers and secrets

Set up MCP servers once, in **Spools**, and pick which each agent gets on its edit page. A setting can name one of your secrets, such as `ACTA_KEY=secret:ACTA_KEY`, which loom fills in only for the agent's process. Secrets are yours alone, sealed like program settings, and kept on the **Secrets** page ([Secrets](secrets.md)).

**Spools**, in Settings, has Acta and T3 Code first, then MCP servers by category, and its search finds the MCP Registry's servers too, marked Community. Each shows what it can do, its tools marked as reading or changing something, where it runs and how it signs in. **Connect** signs in or asks for its key, then asks which agents get it. **Installed** lists your servers and how each stands, with **Try it** or **Reconnect**, **Disconnect** and **Remove**, and the form that changes how one is reached: its name, its command or address, and its settings, one `NAME=value` a line. **Add by hand…** adds one Spools doesn't have, by its command or its address. **Spools…** in the paperclip menu and **Add from Spools** on an agent's edit page open it too.

You never type T3 Code's address. Loom finds T3 by itself, on the computer loom runs on and the others on your Tailscale network, and T3's pane in Spools lists what it found, each with **Connect**. Ask an agent to use T3 and its card shows the T3 it picked, with **Sign in**; the chip under T3's name picks another, or **Enter address manually…**. One T3 reaches all your computers that T3 has linked, and the card lists them once it's connected.

In Code Mode, loom connects to the agent's MCP servers for it, and the agent reaches their tools through its scripts. With Code Mode off, the agent connects to them itself.

Every agent already has a browser, which is part of loom ([The agent's browser](browser.md)), so it isn't an MCP server. If you added one with the old **Add a browser** button, loom removes it when it updates, and your agents use loom's own.

An agent can add a server for you too, when you ask it to. A card in its reply, "Add the MCP server acta", shows its address or command and each setting, with a field for any key you don't keep yet. **Add** keeps that key as your secret, adds the server as your own, gives it to the agent, and tries it. A server that needs you to sign in goes on to **Sign in** and **Later** on the same card. **Cancel** adds nothing. Only you answer the card, and it asks whatever the agent's permission mode.

**Test** on a server starts it as an agent would and says the tools it offers, or why it didn't start.

### Servers you sign in to

Hosted servers such as Acta, Cloudflare and Vercel ask you to sign in instead of taking a key. Add one by its address, with **Add by hand…** under **Installed**. When it needs a sign-in, Installed shows **Sign in** for it, which opens the server's sign-in page in your own browser. Once you've signed in, it says whom you're signed in as, with **Disconnect**, and **Reconnect** says it's signed in.

Loom keeps the sign-in on your instance, sealed like your secrets, renews it before it runs out, and sends it to the server for every agent that has it. An agent never signs in for you: when a server needs you to, the agent is told so and you get a card in the chat with **Sign in**.

A few servers don't let apps sign up by themselves. For those, get a client ID (and secret) from the server and put them in the server's **Client ID** and **Client secret** fields. The secret can be one of your keys, as `secret:KEY`.

## Sharing keys with the people you invite

The people you invite run their agents in sandboxes of their own ([People](people.md)), with their own secrets as their agent programs' settings. To let them use yours, open the program on **Brains** and **Share** its settings, with a number of tokens each person may use a day or a month. Loom counts what each turn uses, as the program reports it. Someone past their budget waits for the next day or month, or adds their own key as a secret with the setting's name, which then wins.
