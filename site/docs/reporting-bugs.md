# Reporting a bug in loom

Bugs in loom go in [aaen-studios/loom's issues](https://github.com/aaen-studios/loom/issues). You can file one yourself, or let an agent that hit one draft it for you.

## Before you report

- Look for it in the [open issues](https://github.com/aaen-studios/loom/issues) and the ones closed lately. A closed one may be fixed in a newer loom: update first.
- Check it's loom's bug. A problem in an agent program, such as Claude Code or Codex, or in an MCP server you connected, goes to its makers.

## What to put in

- The loom version: click the yarn ball at the top left.
- Where: which app (Windows, Mac, Linux or iPhone), and where the server runs (in the desktop app, on a server, or in Docker).
- The agent program, for a problem in a chat.
- The steps that make it happen, what you expected, and what happened instead.
- A screenshot, if it shows the problem.

## What to leave out

- Passwords, API keys, tokens and anything else secret.
- Private messages, and what your agents said in chats that aren't about the bug.
- Personal details: names, addresses, emails and phone numbers.

## Security problems

Never report a security problem in an issue. Report it privately, as [SECURITY.md](../../SECURITY.md) says: [report a vulnerability](https://github.com/aaen-studios/loom/security/advisories/new) on GitHub, or email [hi@aaen.studio](mailto:hi@aaen.studio).

## When an agent finds one

An agent that's fairly sure it hit a bug in loom itself checks whether it's reported already, looks at loom's version, your devices, its own setup and your recent failures, and offers a report on a card at the end of its reply:

- **Report on GitHub** files it on GitHub under your own account, without leaving the chat, once you've connected GitHub in Spools. The card then says "Filed as #742 on GitHub", with a link to the issue. If GitHub refuses it, the card says why and keeps your edits, and **Try again** files it again. Nothing is sent until you click it.
- Without GitHub connected, the card says so, with **Connect**, and **Open GitHub's form** opens GitHub's new-issue page in your browser with the report filled in, for you to file there.
- **Edit** lets you change the title and the report first. **Done** keeps your changes.
- **Add to it instead**, when the agent found an issue like it, opens that issue, to add what you saw there.
- **Not now** closes the card.
- **Don't ask again** stops agents offering reports. Turn it back on with **Offer to report loom bugs** on the Defaults page, under Agents in Settings.

Your secrets are hidden in what the agent writes and in what it reads to write it, but read the report before you file it.
