// loom.rip for AI assistants and search (the llms.txt convention): what loom is, and where the rest is.
import { carries, latest } from '../lib/releases.mjs';
import { GITHUB, GUIDES, INSTALL, MAC_APP, ORIGIN, TESTFLIGHT } from '../lib/site.mjs';

export async function GET() {
	const r = await latest();
	// The Mac app, once the newest release has it.
	const mac = carries(r, MAC_APP);
	const text = `# loom

> loom is a self-hostable agent app. You chat with your own AI agents from the desktop app; they work on your server, or on your own computer if you don't want one. Each agent runs on an agent program, such as Claude, Codex, OpenCode or goose, or any program that speaks the Agent Client Protocol. It's open source, under the MIT license.

${r ? `The newest release is loom ${r.version}.` : ''}

- Each agent has a name, a colour, its instructions and a folder to work in, and asks before what matters: everything, what's risky, or nothing, with rules that allow, ask or deny by site, file, command or tool.
- It runs on a ${mac ? 'Windows PC or a Mac' : 'Windows PC'} with no server, or on a Linux server (\`${INSTALL}\`) or in Docker, and one app signs in to as many servers as you like. The iPhone app, in beta on TestFlight (${TESTFLIGHT}), signs in to either. People invited to a server get agents of their own, each in a sandbox.
- Agents answer with views when words aren't enough: charts, forms, tables, maps, players and small apps, kept up to date while they're live, and saved as your apps. Components for them come from the shop.
- Routines and webhooks, long tasks, a browser of its own for each agent, notes, skills and shared tables, a backup agent program, and plugins that agents write themselves.
- The server and the app's core are written in Calx; the desktop app is native.

loom is made by [Aaen Studios](https://aaen.studio/), which also makes [Calx](https://calxlang.com).

## Pages

- [Download](${ORIGIN}/download/): ${mac ? 'the Windows and Mac apps' : 'the Windows app'}, the iPhone app's TestFlight beta, and the server for Linux, Docker, macOS and Windows
- [Changelog](${ORIGIN}/changelog/): every release, newest first
- [Shop](${ORIGIN}/shop/): Weft components for loom, to browse and install, and to publish your own
- [Guides](${GUIDES}): how to use and run loom
- [Source](${GITHUB}): the code, the plan and the wire protocol
`;
	return new Response(text, { headers: { 'Content-Type': 'text/plain; charset=utf-8' } });
}
