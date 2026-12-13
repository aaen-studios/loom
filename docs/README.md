# Loom's docs

How loom works and why it's built the way it is. The wire protocol is in [protocol/protocol.md](../protocol/protocol.md), and the site in [`site/`](../site/README.md).

An **instance** is one running loom server and its people, on a server or inside the desktop app.

- [Architecture](architecture.md): the server, the core and the apps, sync, storage, testing and the repo
- [Design](design.md): how the desktop app looks and behaves
- [Accounts and devices](accounts.md): accounts, invites, sandboxes, devices, hosts and security
- [Agents](agents.md): agents, memory and background mode
- [Agents run on ACP](acp.md): agent programs, permissions, loom's tools, Code Mode and MCP servers
- [Agents that do things](agents-that-do-things.md): the browser, secrets, pages and cards, drafts, queues, fallbacks, access on a card, usage, scripts, and diagnosis and bug reports
- [Agent computers](computers.md)
- [Routines](routines.md): routines and outside events
- [The chat](chat.md): files, links, cards, mentions, the composer, search, group chats and the sidebar
- [Integrations](integrations.md): T3 threads, chat apps, Acta and filing loom's bugs on GitHub
- [Notifications and push](notifications.md)
- [Voice](voice.md): voice and live mode
- [Plugins](plugins.md)
- [Moving an instance](moving.md): moving and importing
- [Updates and versions](updates.md)
- [Releasing](releasing.md)
- [The apps](apps.md): the iPhone app and the desktop app on GPUI
- Weft, loom's UI language: [the decisions](weft.md), [the spec](weft-spec.md), [the tree](weft-ir.md), [real apps](weft-apps.md), and the [guide](weft-guide.md) and [reference](weft-reference.md) agents read
- [How agents' pages look](html-design.md)

## Principles

1. **Loom waits for Calx.** When loom needs something Calx doesn't have, it's built into Calx first (std, compiler or runtime), and then loom uses it. No workarounds in loom, and no other language to get around it. Each gap becomes a card on the Calx board and blocks the loom work that needs it.
2. **One core, a native app per platform.** The desktop app is GPUI (Rust) on Windows, macOS and Linux, and the iPhone app is Swift. Both link the same Calx core, so they can't disagree about data, sync or the protocol. Only their screens differ, and the phone does less than the desktop where that suits a phone.
3. **The apps hold no logic.** GPUI and Swift draw screens and reach the system. Everything else lives in Calx.
4. **Self-hosted, for several people.** An instance has accounts. The owner invites people, and each person's data is their own.
5. **A server is optional.** The desktop app can run an instance itself, with the same server code, for people who don't want a server. Only the desktop apps can. The phone always connects to an instance somewhere else.
6. **Agents can do anything the app can.** Every action in the app is a command in the protocol, and every command is also a tool. An agent can set up agents, routines, ACP agents, plugins and invites, and even install loom on a new server and move the instance there.
7. **Everything moves.** An instance moves whole between computers and servers, and the apps follow it on their own.
