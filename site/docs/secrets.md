# Secrets

Keep your passwords, API keys and tokens, card and account numbers, and notes such as recovery codes in **Settings › Secrets**. Agents use them by name, and never see what they are.

## The Secrets page

The pills over the list show one kind at a time: **All**, **Passwords**, **Keys**, **Cards** or **Notes**. Pick a secret to see it beside the list: its name, kind, username, value, sites and note, and where agents may use it.

- **New secret** adds one. A name is letters, digits, `_`, `-` and `.`, such as `FIKEN_TOKEN`, and it's what agents and settings call it by.
- **Show** asks for Windows Hello first (Touch ID on a Mac, Face ID on the iPhone), and only then shows the value. Your activity notes each time.
- Change any field where it is, the name too. MCP servers and agent programs' settings that use the secret follow a new name.
- **Sites** are where an agent's browser may fill it in. Take one off with its ×.
- **Agents may use it** lists each place you've allowed, by agent. **Take off** takes one away, so the agent asks again next time.
- **Delete** removes the secret.

Values are sealed on your instance with its `secret.key`, and so are usernames and notes.

## How agents use them

An agent lists your secrets by name and kind, never their values, usernames or notes, and uses one by its name where loom puts it in:

- **A page in its browser**: it types the secret into a field ([The agent's browser](browser.md#secrets)).
- **An MCP server or an agent program**: a setting names the secret, and loom fills it in only for that process ([MCP servers and secrets](agents.md#mcp-servers-and-secrets)).
- **A command**: the agent runs a command with the secret in an environment variable, such as `curl -H "Authorization: Bearer $FIKEN_TOKEN" …`, where its own commands run.
- **An HTTP call**: the agent makes one GET or POST with the secret in a header, such as `Authorization: Bearer …`.

Whatever a command or a call prints comes back to the agent with every one of your values hidden as •••••, so a value never lands in the chat or the activity log.

## The first time, you're asked

The first time an agent uses a secret somewhere new (a site, commands, or calls to a host), the chat asks you, with the command or the call it would run and the secret named in it. **Allow** lets that agent use it there from then on; the menu beside it has **Allow once** and **Allow every agent**. **Deny** runs nothing.

An agent set to **Doesn't ask** isn't asked again for a secret you've let it use somewhere: it uses it anywhere, and your activity log says each time, by name. It's still asked the first time for a secret it has never been let use.

A routine's run never waits for your answer, since you may not be there. Where it would ask, it stops, failed, and you get a notification saying what it needed. Let the agent use the secret once in a chat, and its routines use it there from then on.

## Giving an agent a secret

An agent's settings list the secrets it may use without asking, under **Connections**, each with where: **Anywhere**, or the places you've allowed. **Add** gives it another of your secrets to use anywhere, without asking, whatever its permission mode. **Take off** takes away every place you've allowed for that agent, so it asks again next time. A secluded agent can't use your secrets, so it has no list. On the iPhone, it's **Secrets** in the agent's ⋯ menu.

## When an agent needs one you don't keep

The agent asks on a card in its reply, never in the chat: what it needs and why, the name and kind it offers, a field for the value, and where it would use it. Change the name or kind if you like, paste the value, and pick where it may use it, or **Ask each time**. **Save** keeps it; **Not now** tells the agent no. The agent hears what you kept it as, never what it is.
