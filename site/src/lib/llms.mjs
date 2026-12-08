// What llms.txt and llms-full.txt say about loom (the llms.txt convention, llmstxt.org): what it is,
// in sentences that can be quoted alone, the facts, and where the rest is.
import { carries, latest } from './releases.mjs';
import { guides } from './guides.mjs';
import { ANSWERS, CALX, GITHUB, GUIDES, INSTALL, LINUX_APP, MAC_APP, ORIGIN, STUDIO, SUMMARY, TESTFLIGHT } from './site.mjs';

/** The top both files share: the summary, the facts and the official addresses. */
async function top() {
	const r = await latest();
	const apps = ['Windows', ...(carries(r, MAC_APP) ? ['macOS'] : []), ...(carries(r, LINUX_APP) ? ['Linux'] : [])];
	return `# loom

> ${SUMMARY.join(' ')}

${r ? `The newest release is loom ${r.version}, from ${r.date.slice(0, 10)}.` : ''}

The official site is ${ORIGIN}/ and the official source is ${GITHUB}. loom is made by [${STUDIO.name}](${STUDIO.url}).

- **Apps.** Native desktop apps for ${apps.length > 1 ? `${apps.slice(0, -1).join(', ')} and ${apps.at(-1)}` : apps[0]}, and an iPhone app, in beta on TestFlight (${TESTFLIGHT}). The desktop app can run everything itself with no server and no account; the iPhone app connects to a loom server or to the desktop app.
- **On your own server.** \`${INSTALL}\` installs loom on a Linux server as a service, over HTTPS with Caddy or on your tailnet with Tailscale. It runs in Docker too, and one app signs in to as many servers as you like. A whole instance is one folder, to back up or move.
- **Agent programs.** Each agent runs on an agent program over the Agent Client Protocol (ACP): Claude Code (Claude Agent), Codex, OpenCode, goose, GitHub Copilot, Gemini CLI, Grok Build and the rest of the ACP Registry, which loom installs for you. They use your own subscription (such as Claude Max or ChatGPT) or your API key; loom adds no fee.
- **Several agents, several people.** Each agent has a name, a colour, instructions, a folder and a brain of its own, and group chats put several agents in one chat. People invited to a server get their own chats and agents, each in a sandbox.
- **Views.** Agents answer with charts, forms, tables, maps and small apps, drawn natively in the chat and kept up to date while they're live, written in Weft, loom's UI language. Components for them come from the shop (${ORIGIN}/shop/).
- **Routines.** Agents work on a schedule, a webhook or an event, out of the chat, and post only when they have something to say. Long tasks carry on after a restart.
- **Permissions.** Each agent asks first, asks when it's risky, or doesn't ask, with rules that allow, ask or deny by site, file, command or tool, and an activity log.
- **And.** Secrets agents use by name without seeing them, a browser and a computer of its own for each agent, notes and skills, voice, Spools for MCP servers and apps, email drafts you approve, a backup brain, and plugins.
- **Open source.** MIT licensed and free. The server and the app's core are written in [Calx](${CALX}), a language ${STUDIO.name} makes; the desktop app is native Rust (GPUI) and the iPhone app Swift.
- **Privacy.** loom sends nothing about you unless its owner says yes to a few anonymous counts a day, shown byte for byte in Settings.
`;
}

/** The pages and guides, as llms.txt's lists of links. */
function links() {
	const list = guides()
		.map((g) => `- [${g.text.match(/^# (.+)$/m)?.[1] ?? g.file}](${g.url})`)
		.join('\n');
	return `## Pages

- [Home](${ORIGIN}/): what loom is, a live copy of the app, and questions answered
- [Download](${ORIGIN}/download/): the desktop apps, the iPhone app's TestFlight beta, and the server for Linux, Docker, macOS and Windows
- [Changelog](${ORIGIN}/changelog/): every release, newest first, also as an Atom feed (${ORIGIN}/changelog.xml)
- [Shop](${ORIGIN}/shop/): components for agents' views, to browse and install, and to publish your own
- [Stats](${ORIGIN}/stats/): downloads and reporting instances a day
${ANSWERS.map((a) => `- [${a.label}](${ORIGIN}${a.href}): ${a.about}`).join('\n')}

## Guides

${list}

## Source

- [Repository](${GITHUB}): the code, issues and releases
- [Wire protocol](${GITHUB}/blob/main/protocol/protocol.md): how the apps talk to a loom instance
- [How loom works](${GITHUB}/tree/main/docs): architecture, agents, routines, views and Weft
- [Calx](${CALX}): the language loom's server and core are written in

## Optional

- [Every guide in one file](${ORIGIN}/llms-full.txt)
- [${STUDIO.name}](${STUDIO.url})
`;
}

export async function short() {
	return `${await top()}\n${links()}`;
}

export async function full() {
	const all = guides()
		.map((g) => `---\n\nFrom ${g.url}\n\n${g.text}\n`)
		.join('\n');
	return `${await top()}\nThis file has every user guide (${GUIDES}) in one place, below. The short version, with the site's pages, is ${ORIGIN}/llms.txt.\n\n${all}`;
}
