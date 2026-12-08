// The site's fixed facts, in one place.

/** The site's one address. */
export const ORIGIN = 'https://loom.rip';

/** loom's repository. */
export const GITHUB = 'https://github.com/aaen-studios/loom';

/** The user guides, which stay on GitHub. */
export const GUIDES = `${GITHUB}/tree/main/site/docs`;

/** The newest release's files, through loom.rip, which counts each download and sends it on to the release (stats/README.md): each stays the newest without the site being built again. */
export const DOWNLOAD = `${ORIGIN}/download`;

/** The desktop apps' downloads in a release: Windows' installer, the Mac's disk image and Linux's AppImage, for x86_64 and for Arm. */
export const WINDOWS_APP = 'loom-setup.exe';
export const MAC_APP = 'loom-mac.dmg';
export const LINUX_APP = 'loom-linux-x86_64.AppImage';
export const LINUX_ARM_APP = 'loom-linux-aarch64.AppImage';

/** What a server runs to install loom: the newest release's script, through loom.rip. */
export const INSTALL = `curl -fsSL ${DOWNLOAD}/install.sh | sudo sh`;

/** The Docker image, and the command that runs it. */
export const IMAGE = 'ghcr.io/aaen-studios/loom';
export const DOCKER = `docker run -d --name loom -p 127.0.0.1:8790:8790 -v loom-data:/data ${IMAGE}`;

/** The studio, for the footer's credit and the structured data, with its other homes. */
export const STUDIO = { name: 'Aaen Studios', url: 'https://aaen.studio/', sameAs: ['https://github.com/aaen-studios', 'https://x.com/aaenstudios'] };

/** Calx, the language loom's server and the app's core are written in. */
export const CALX = 'https://calxlang.com';

/**
 * What loom is, in sentences that stand on their own: the structured data, llms.txt and the
 * search results say it in these words, so an answer quoting any one of them is right.
 */
export const SUMMARY = [
	'loom is a free, open-source, self-hosted app for your own AI agents.',
	'It has native desktop apps for Windows, macOS and Linux and an iPhone app, which run your agents on your computer or sign in to loom on your own server.',
	'Each agent runs on Claude Code, Codex or any other program that speaks the Agent Client Protocol (ACP), on your own subscription or API key.',
	'Agents answer with live views as well as words, work on routines and webhooks while you are away, and ask before anything that matters; components for their views come from the loom shop.',
];

/** The iPhone app's public TestFlight link, the only way to get it until it's on the App Store. */
export const TESTFLIGHT = 'https://testflight.apple.com/join/WEZXwdPC';

/** The pages that answer what people ask about loom, for the footer's Uses and llms.txt. */
export const ANSWERS = [
	{ href: '/self-hosted-ai-agents/', label: 'Self-hosted AI agents', about: 'what loom is, where it runs and what stays with you' },
	{ href: '/claude-code-on-your-phone/', label: 'Claude Code on your phone', about: 'Claude Code and Codex agents from the iPhone app' },
	{ href: '/multiple-ai-agents/', label: 'Several agents, one server', about: 'each agent its own, group chats, routines and several people' },
];
