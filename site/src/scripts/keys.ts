// The app's keyboard shortcuts in the live copy (docs/chat.md, "Keyboard shortcuts"; the app's
// desktop/src/switcher_ui.rs, model/switcher.rs and model/shortcuts.rs): Ctrl+K opens the quick
// switcher, a wide palette over a scrim that finds the agents, the chats, the apps, the settings
// pages, actions and messages in the demo, and Ctrl+/ the list of every
// shortcut. ⌘ on a Mac.

const escape = (w: string) => w.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
/** Where `word` starts a word in `text`, both in lower case. */
const wordStart = (text: string, word: string) => {
	const m = new RegExp(`(^|[^\\p{L}\\p{N}])${escape(word)}`, 'u').exec(text);
	return m ? m.index + m[1].length : -1;
};

/** How well `text` answers `query`, best first, as the app ranks them (model/switcher.rs, rank). */
function rank(text: string, query: string): number | null {
	const t = text.trim().toLowerCase();
	const q = query.trim().toLowerCase();
	if (!q || !t) return null;
	const words = q.split(/\s+/);
	if (t === q) return 0;
	if (t.startsWith(q)) return 1;
	if (words.every((w) => wordStart(t, w) >= 0)) return 2;
	if (t.includes(q)) return 3;
	if (words.every((w) => t.includes(w))) return 4;
	return null;
}

type Marks = [number, number][];

/** As the app's `matched`: the rank, then (5) the letters in order from a word's start; and the letters found. */
function matched(text: string, query: string): [number, Marks] | null {
	const low = text.toLowerCase();
	const q = query.trim().toLowerCase();
	const r = rank(text, query);
	if (r !== null) {
		const marks: Marks = [];
		if (r === 0 || r === 1 || r === 3) {
			const i = low.indexOf(q);
			if (i >= 0) marks.push([i, i + q.length]);
		} else
			for (const w of q.split(/\s+/)) {
				const i = r === 2 ? wordStart(low, w) : low.indexOf(w);
				if (i >= 0) marks.push([i, i + w.length]);
			}
		return [r, marks];
	}
	const letters = [...q.replace(/\s+/g, '')];
	if (letters.length < 2) return null;
	let best: [number, Marks] | null = null;
	for (let s = low.indexOf(letters[0]); s >= 0; s = low.indexOf(letters[0], s + 1)) {
		if (s > 0 && /[\p{L}\p{N}]/u.test(low[s - 1])) continue;
		let at = s + 1;
		const marks: Marks = [[s, at]];
		let all = true;
		for (const c of letters.slice(1)) {
			const j = low.indexOf(c, at);
			if (j < 0) {
				all = false;
				break;
			}
			marks.push([j, j + 1]);
			at = j + 1;
		}
		if (!all) break;
		if (!best || at - s < best[0]) best = [at - s, marks];
	}
	return best && best[0] <= letters.length * 3 + 4 ? [5, best[1]] : null;
}

/** As the app's `scored`: by the name, else (10 and on) each word in the name or the words, with the word found. */
function scored(title: string, words: string, query: string): [number, Marks, string?] | null {
	const m = matched(title, query);
	if (m) return [m[0] * 100, m[1]];
	const r = rank(`${title} ${words}`, query);
	if (r === null) return null;
	const low = title.toLowerCase();
	const marks: Marks = [];
	let hit: string | undefined;
	let place = 99;
	const list = words.split(/\s+/);
	for (const w of query.trim().toLowerCase().split(/\s+/)) {
		const i = wordStart(low, w);
		if (i >= 0) marks.push([i, i + w.length]);
		else if (hit === undefined) {
			let at = list.findIndex((x) => x.startsWith(w));
			if (at < 0) at = list.findIndex((x) => x.includes(w));
			if (at >= 0) [hit, place] = [list[at], Math.min(at, 99)];
		}
	}
	// As good, the page that has the word nearer the start of what's on it.
	return [(10 + r) * 100 + place, marks, hit];
}

/** Every shortcut, as model/shortcuts.rs lists them. */
function shortcuts(mac: boolean): [string, string][] {
	const k = (keys: string[]) =>
		mac
			? keys.map((x) => ({ Mod: '⌘', Ctrl: '⌃', Alt: '⌥', Shift: '⇧' })[x] ?? x).join('')
			: keys.map((x) => (x === 'Mod' ? 'Ctrl' : x)).join('+');
	const step = mac ? ['Alt', 'Mod'] : ['Alt'];
	return [
		['Quick switcher', k(['Mod', 'K'])],
		['Keyboard shortcuts', k(['Mod', '/'])],
		['Next agent', k([...step, '↓'])],
		['Previous agent', k([...step, '↑'])],
		['New agent', k(['Mod', 'N'])],
		['Write a message', k(['Mod', 'L'])],
		['Stop the reply', k(['Mod', '.'])],
		['Settings', k(['Mod', ','])],
		['Search every chat', k(['Mod', 'Shift', 'F'])],
		['Find in the chat', k(['Mod', 'F'])],
		['Show or hide the sidebar', k(['Mod', 'B'])],
		['Attach files', k(['Mod', 'U'])],
		['Paste as plain text', k(['Mod', 'Shift', 'V'])],
		['Pick an answer on a card', k(['Mod', '1–9'])],
		['Pinned messages', k(['Mod', 'Shift', 'P'])],
		['Live mode or dictation', k(['Ctrl', 'Shift', 'Space'])],
	];
}

// Lucide's outlines for the rows that have no thread.
const PATHS: Record<string, string> = {
	user: '<circle cx="12" cy="8" r="5"/><path d="M20 21a8 8 0 0 0-16 0"/>',
	palette: '<circle cx="13.5" cy="6.5" r=".5"/><circle cx="17.5" cy="10.5" r=".5"/><circle cx="8.5" cy="7.5" r=".5"/><circle cx="6.5" cy="12.5" r=".5"/><path d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2z"/>',
	chat: '<path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/>',
	chats: '<path d="M14 9a2 2 0 0 1-2 2H6l-4 4V4a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2z"/><path d="M18 9h2a2 2 0 0 1 2 2v11l-4-4h-6a2 2 0 0 1-2-2v-1"/>',
	bell: '<path d="M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9"/><path d="M10.3 21a1.94 1.94 0 0 0 3.4 0"/>',
	mic: '<path d="M12 19v3"/><path d="M19 10v2a7 7 0 0 1-14 0v-2"/><rect x="9" y="2" width="6" height="13" rx="3"/>',
	sliders: '<path d="M21 4h-7M10 4H3M21 12h-9M8 12H3M21 20h-5M12 20H3M14 2v4M8 10v4M16 18v4"/>',
	brain: '<path d="M12 5a3 3 0 1 0-5.997.125 4 4 0 0 0-2.526 5.77 4 4 0 0 0 .556 6.588A4 4 0 1 0 12 18Z"/><path d="M12 5a3 3 0 1 1 5.997.125 4 4 0 0 1 2.526 5.77 4 4 0 0 1-.556 6.588A4 4 0 1 1 12 18Z"/>',
	book: '<path d="M12 7v14"/><path d="M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z"/>',
	key: '<path d="M2.586 17.414A2 2 0 0 0 2 18.828V21a1 1 0 0 0 1 1h3a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h1a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h.172a2 2 0 0 0 1.414-.586l.814-.814a6.5 6.5 0 1 0-4-4z"/>',
	clock: '<circle cx="12" cy="12" r="10"/><path d="M12 6v6l4 2"/>',
	list: '<path d="M13 5h8M13 12h8M13 19h8"/><path d="m3 17 2 2 4-4"/><rect x="3" y="4" width="6" height="6" rx="1"/>',
	plus: '<path d="M5 12h14M12 5v14"/>',
	users: '<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M22 21v-2a4 4 0 0 0-3-3.87M16 3.13a4 4 0 0 1 0 7.75"/>',
	pencil: '<path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z"/>',
	stop: '<circle cx="12" cy="12" r="10"/><rect x="9" y="9" width="6" height="6" rx="1"/>',
	gear: '<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/>',
	keyboard: '<path d="M10 8h.01M12 12h.01M14 8h.01M16 12h.01M18 8h.01M6 8h.01M7 16h10M8 12h.01"/><rect width="20" height="16" x="2" y="4" rx="2"/>',
	search: '<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>',
	panel: '<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M9 3v18"/>',
	pin: '<path d="M12 17v5"/><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/>',
	moon: '<path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/>',
	sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2m-7.07-14.07 1.41 1.41m11.32 11.32 1.41 1.41M2 12h2m16 0h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"/>',
	monitor: '<rect width="20" height="14" x="2" y="3" rx="2"/><path d="M8 21h8M12 17v4"/>',
	footprints: '<path d="M4 16v-2.38C4 11.5 2.97 10.5 3 8c.03-2.72 1.49-6 4.5-6C9.37 2 10 3.8 10 5.5c0 3.11-2 5.66-2 8.68V16a2 2 0 1 1-4 0Z"/><path d="M20 20v-2.38c0-2.12 1.03-3.12 1-5.62-.03-2.72-1.49-6-4.5-6C14.63 6 14 7.8 14 9.5c0 3.11 2 5.66 2 8.68V20a2 2 0 1 0 4 0Z"/><path d="M16 17h4"/><path d="M4 13h4"/>',
	sparkles: '<path d="M9.94 15.5A2 2 0 0 0 8.5 14.06l-6.13-1.58a.5.5 0 0 1 0-.96L8.5 9.94A2 2 0 0 0 9.94 8.5l1.58-6.13a.5.5 0 0 1 .96 0L14.06 8.5A2 2 0 0 0 15.5 9.94l6.13 1.58a.5.5 0 0 1 0 .96L15.5 14.06a2 2 0 0 0-1.44 1.44l-1.58 6.13a.5.5 0 0 1-.96 0z"/><path d="M20 3v4M22 5h-4M4 17v2M5 18H3"/>',
};

// The settings popup's pages, as settings.rs lists them, with some of what's on each.
const PAGES: [string, string, string, string][] = [
	['Main settings', 'You', 'sliders', 'interface size scale zoom chat text display theme start login tray updates whats new release notes about star'],
	['Devices', 'You', 'monitor', 'add your phone pair iphone qr code'],
	['About you', 'You', 'user', 'profile name instructions notes import'],
	['Appearance', 'You', 'palette', 'theme app icon system dark light interface text size font emoji'],
	['Chat', 'You', 'chat', 'tool calls thoughts context send enter suggest next message bubbles width'],
	['Notifications and sounds', 'You', 'bell', 'notifications sounds views can play sound quiet hours'],
	['Voice', 'You', 'mic', 'dictation dictate microphone speech read aloud'],
	['Agents', 'Agents', 'users', 'profiles names roles instructions'],
	['Brains', 'Agents', 'brain', 'models programs claude codex gemini tokens limits'],
	['Skills', 'Agents', 'book', 'how to proposals suggestions'],
	['Spools', 'Agents', 'plus', 'integrations catalog mcp servers tools connectors shop components weft packages publish install'],
	['Routines', 'Work', 'clock', 'schedule every day cron webhook history'],
	['This server', 'Devices', 'monitor', 'this computer'],
];

// The person's apps (docs/weft-spec.md, "Apps"; model/switcher.rs, app_rows): each one's name, its
// icon, the agent that saved it, and its view's title, which finds it too.
const APPS: [string, string, string, string][] = [['5k tracker', 'footprints', 'Juniper', '5 km since spring']];

// The actions, as model/switcher.rs lists them: their name, icon, shortcut's name and other words.
const ACTS: [string, string, string, string][] = [
	['New agent', 'plus', 'New agent', 'make create add'],
	['Settings', 'gear', 'Settings', 'preferences options prefs config'],
	['Keyboard shortcuts', 'keyboard', 'Keyboard shortcuts', 'keys hotkeys list'],
	['Search every chat', 'search', 'Search every chat', 'find messages'],
	['Find in the chat', 'search', 'Find in the chat', 'search this'],
	['Show or hide the sidebar', 'panel', 'Show or hide the sidebar', 'toggle collapse'],
	['Pinned messages', 'pin', 'Pinned messages', 'pins'],
	['Dark theme', 'moon', '', 'appearance mode night colours colors'],
	['Light theme', 'sun', '', 'appearance mode day colours colors'],
	['Theme as the system has it', 'monitor', '', 'appearance mode auto colours colors'],
	["What's new", 'sparkles', '', 'release notes changelog update version'],
];

const el = (tag: string, cls: string, text?: string) => {
	const e = document.createElement(tag);
	e.className = cls;
	if (text !== undefined) e.textContent = text;
	return e;
};

/** `text`, with the letters in `marks` in bold. */
const bolded = (cls: string, text: string, marks: Marks = []) => {
	const e = el('span', cls);
	let at = 0;
	for (const [a, b] of [...marks].sort((x, y) => x[0] - y[0])) {
		if (a < at) continue;
		e.append(text.slice(at, a), el('b', '', text.slice(a, b)));
		at = b;
	}
	e.append(text.slice(at));
	return e;
};

/** A row with an agent face, a group chat's weave, or an icon. */
type Row = {
	group: string;
	kind: 'agent' | 'chat' | 'app' | 'page' | 'act' | 'message' | 'all';
	title: string;
	line: string;
	words?: string;
	marks?: Marks;
	when?: string;
	keys?: string;
	color?: string;
	glyph?: Element;
	icon?: string;
	go: () => void;
	el?: HTMLElement;
};

/** What the demo knows of its messages: their words, who said them, and opening one's chat at it. */
type Chats = {
	words: (row: HTMLElement) => string;
	who: (row: HTMLElement) => string;
	open: (row: HTMLElement) => void;
	current: (row: HTMLElement) => boolean;
	panel: (page: string, agent?: string) => void;
	savedApp: () => void;
	pause: () => void;
	/** Ctrl+B: opens the rail into the sidebar, or collapses the sidebar to the rail. */
	bar: () => void;
};

export function keysIn(app: HTMLElement, chat: Chats) {
	const mac = document.documentElement.dataset.os === 'mac';
	const sw = app.querySelector<HTMLElement>('[data-switcher]')!;
	const swIn = sw.querySelector<HTMLInputElement>('input')!;
	const placeholder = swIn.placeholder;
	let scope: 'all' | 'current' | undefined;
	const swList = sw.querySelector<HTMLElement>('[data-switch-list]')!;
	const hints = [...sw.querySelectorAll<HTMLElement>('.sw-hint')];
	const ks = app.querySelector<HTMLElement>('[data-shortcuts]')!;
	const ksIn = ks.querySelector<HTMLInputElement>('input')!;
	const ksList = ks.querySelector<HTMLElement>('[data-keys-list]')!;
	let rows: Row[] = [];
	let lit = 0;
	// What was opened from it lately, the last first, by title.
	const recent: string[] = [];

	const face = (id: string) =>
		app.querySelector<SVGElement>(`.side [data-agent="${CSS.escape(id)}"] svg[data-loop]`) ?? undefined;
	const roster = () => [...app.querySelectorAll<HTMLElement>('.side [data-agent]')];
	// The agents as the sidebar shows them, with what each is for.
	const agents = (): Row[] =>
		roster().map((a) => ({
			group: 'Agents',
			kind: 'agent',
			title: a.dataset.displayName ?? a.dataset.agent!,
			line: a.dataset.for ?? '',
			glyph: face(a.dataset.agent!),
			go: () => {
				const agent = a.dataset.agent!;
				if (agent === 'Moss' || agent === 'Juniper') a.click();
				else chat.panel('agent', agent);
			},
		}));
	const chats = (): Row[] =>
		[...app.querySelectorAll<HTMLElement>('.side [data-room]')].map((r) => ({
			group: 'Chats',
			kind: 'chat',
			title: r.dataset.room!,
			line: 'Group chat',
			when: 'just now',
			glyph: r.querySelector('.weave') ?? undefined,
			go: () => r.click(),
		}));
	const apps = (): Row[] =>
		APPS.map(([title, icon, agent, words]) => ({
			group: 'Apps',
			kind: 'app',
			title,
			line: agent,
			words,
			color: face(agent)?.dataset.color,
			icon,
			go: chat.savedApp,
		}));
	const panes: Record<string, string> = {
		'Main settings': 'main', 'About you': 'about', Appearance: 'appearance', Chat: 'chat',
		'Notifications and sounds': 'alerts', Devices: 'phone', Voice: 'voice',
		Agents: 'agents', Brains: 'brain', Spools: 'spools', Routines: 'routines', Skills: 'skills', 'This server': 'server',
	};
	const settings = (page = 'settings') => chat.panel(page);
	const pages = (): Row[] => [
		...roster().flatMap((row) => {
			const id = row.dataset.agent!;
			const name = row.dataset.displayName ?? id;
			return [
				['agent', `Edit ${name}`, 'Settings', 'profile role instructions brain model permissions connections'],
				['memory', `What ${name} remembers`, 'Memory', 'memories notes'],
				['activity', `What ${name} did`, 'Activity', 'history tools'],
			].map(([page, title, line, words]): Row => ({
				group: 'Settings', kind: 'page', title, line, words, glyph: face(id),
				go: () => chat.panel(page, id),
			}));
		}),
		...PAGES.map(([title, head, icon, words]): Row => ({
			group: 'Settings',
			kind: 'page',
			title,
			line: `Settings · ${head}`,
			words: `settings ${head.toLowerCase()} ${words}`,
			icon,
			go: () => settings(panes[title] ?? 'all'),
		})),
	];
	const keysOf = (what: string) => shortcuts(mac).find(([w]) => w === what)?.[1] ?? '';
	const acts = (): Row[] =>
		ACTS.map(([title, icon, shortcut, words]) => ({
			group: 'Actions',
			kind: 'act',
			title,
			line: '',
			words,
			icon,
			keys: shortcut ? keysOf(shortcut) : '',
			go: () => {
				if (title === 'Keyboard shortcuts') show(ks, true);
				else if (title === 'New agent') app.querySelector<HTMLButtonElement>('[data-new-agent]')!.click();
				else if (title === 'Settings') settings();
				else if (title === 'Search every chat') search('all');
				else if (title === 'Find in the chat') search('current');
				else if (title === 'Pinned messages') app.querySelector<HTMLButtonElement>('[data-pins]')?.click();
				else if (title === 'Show or hide the sidebar') chat.bar();
				else if (title === 'Dark theme' || title === 'Light theme' || title === 'Theme as the system has it') {
					const mode = title === 'Dark theme' ? 'dark' : title === 'Light theme' ? 'light' : 'system';
					document.querySelector<HTMLButtonElement>(`[data-theme-pick="${mode}"]`)?.click();
				}
				// The app shows the notes in a popup; here, the changelog has them.
				else if (title === "What's new") window.location.href = '/changelog/';
			},
		}));
	// The messages with every word of what's typed, as messages.search finds them: the words
	// around the first, and who said it and when.
	const messages = (q: string): Row[] => {
		const words = q.toLowerCase().split(/\s+/).filter(Boolean);
		if (q.trim().length < 2) return [];
		const out: Row[] = [];
		for (const m of app.querySelectorAll<HTMLElement>('.msgs .row[data-msg]:not(.unsent, .deleted)')) {
			if (scope === 'current' && !chat.current(m)) continue;
			const text = chat.words(m);
			const low = text.toLowerCase();
			if (!text || !words.every((w) => low.includes(w))) continue;
			const at = Math.max(0, low.indexOf(words[0]) - 24);
			const title = (at > 0 ? '…' : '') + text.slice(at, at + 90);
			const i = title.toLowerCase().indexOf(words[0]);
			out.push({
				group: 'Messages',
				kind: 'message',
				title,
				marks: i >= 0 ? [[i, i + words[0].length]] : [],
				line: chat.who(m),
				when: m.dataset.when,
				glyph: face(m.dataset.by ?? (m.closest('.mine') ? 'Juniper' : m.closest('.moss') ? 'Moss' : '')),
				icon: 'users',
				go: () => chat.open(m),
			});
		}
		return out;
	};

	const light = (i: number) => {
		lit = rows.length ? (i + rows.length) % rows.length : 0;
		rows.forEach((r, k) => r.el!.classList.toggle('lit', k === lit));
		rows[lit]?.el!.scrollIntoView({ block: 'nearest' });
	};
	const icon = (name: string) => {
		const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
		s.setAttribute('viewBox', '0 0 24 24');
		s.setAttribute('class', 'i');
		s.setAttribute('aria-hidden', 'true');
		s.innerHTML = PATHS[name] ?? '';
		return s;
	};
	const caps = (keys: string) => {
		const e = el('span', 'sw-caps');
		const held = keys.match(/^[⌘⌥⇧⌃]*/)![0];
		const parts = keys.includes('+') ? keys.split('+') : [...held, keys.slice(held.length)];
		for (const k of parts) if (k) e.append(el('span', 'sw-cap', k));
		return e;
	};
	const draw = () => {
		const raw = swIn.value.trim();
		const only = scope ? '' : raw.startsWith('>') ? 'act' : raw.startsWith('@') ? 'agent' : '';
		const q = only ? raw.slice(1).trim() : raw;
		// Each group with its best match, by which the groups typed for are in order.
		const sections: [string, Row[], number, number][] = [];
		const push = (group: string, list: Row[], max: number, best = 0) => {
			if (list.length) sections.push([group, list.slice(0, max).map((r) => ({ ...r, group })), list.length, best]);
		};
		const lately = (r: Row) => {
			const i = recent.indexOf(r.title);
			return i < 0 ? 1e9 : i;
		};
		const ranked = (list: Row[], by: (r: Row) => [number, Marks, string?] | null) =>
			list
				.map((r, i) => {
					const s = by(r);
					if (!s) return null;
					const [score, marks, hit] = s;
					const said = hit && r.line.toLowerCase().includes(hit.toLowerCase());
					return [score, lately(r), i, { ...r, marks, line: hit && !said ? (r.line ? `${r.line} · ${hit}` : hit) : r.line }] as const;
				})
				.filter((x) => x !== null)
				.sort((a, b) => a![0] - b![0] || a![1] - b![1] || a![2] - b![2])
				.map((x) => x![3]);
		const best = (list: Row[], by: (r: Row) => [number, Marks, string?] | null) => (list.length ? (by(list[0])?.[0] ?? 0) : 0);
		if (scope) {
			push('Messages', messages(q), 30);
		} else if (!q && !only) {
			const all = [...agents(), ...chats(), ...apps(), ...pages(), ...acts()];
			const first = recent.map((t) => all.find((r) => r.title === t)).filter((r): r is Row => !!r);
			const fill = [...first, ...agents().slice(0, 5), ...chats()].filter((r, i, a) => a.findIndex((x) => x.title === r.title) === i);
			push('Recent', fill, 8);
			push('Actions', acts(), 4);
		} else if (!q) push(only === 'act' ? 'Actions' : 'Agents', only === 'act' ? acts() : agents(), 99);
		else {
			if (only !== 'act')
				{
				const by = (a: Row) => { const s = scored(a.title, a.line, q); return s && ([s[0], s[1]] as [number, Marks]); };
				const list = ranked(agents(), by);
				push('Agents', list, only ? 99 : 5, best(list, by));
			}
			if (!only) {
				const byChat = (c: Row) => { const m = matched(c.title, q); return m && ([m[0] * 100, m[1]] as [number, Marks]); };
				const chatList = ranked(chats(), byChat);
				push('Chats', chatList, 6, best(chatList, byChat));
				const byApp = (a: Row) => { const s = scored(a.title, a.words!, q); return s && ([s[0], s[1]] as [number, Marks]); };
				const appList = ranked(apps(), byApp);
				push('Apps', appList, 5, best(appList, byApp));
				const byPage = (p: Row) => scored(p.title, p.words!, q);
				const pageList = ranked(pages(), byPage);
				push('Settings', pageList, 6, best(pageList, byPage));
			}
			if (only !== 'agent')
				{
				const by = (a: Row) => { const s = scored(a.title, a.words!, q); return s && ([s[0], s[1]] as [number, Marks]); };
				const list = ranked(acts(), by);
				push('Actions', list, only ? 99 : 5, best(list, by));
			}
			if (!only) push('Messages', messages(q), 5, 1e9);
			// Stable: as good, Agents, Chats, Apps, Settings, Actions, then Messages.
			sections.sort((a, b) => a[3] - b[3]);
		}
		const found = sections.flatMap(([, list]) => list);
		if (q && !only && !scope) found.push({ group: '', kind: 'all', title: `Search every chat for “${q}”`, line: '', keys: keysOf('Search every chat'), go: () => search('all', q) });
		for (const h of hints) h.hidden = !!raw || !!scope;
		swList.replaceChildren();
		const counted = new Map(sections.map(([g, list, n]) => [g, list.length < n ? `${list.length} of ${n}` : `${n}`]));
		let group = '';
		for (const r of found) {
			if (r.group && r.group !== group) {
				const head = el('div', 'sw-group');
				head.append(el('span', '', (group = r.group)), el('span', '', q ? counted.get(r.group) : ''));
				swList.append(head);
			}
			const row = el('button', `sw-row${r.kind === 'all' ? ' sw-all' : ''}`);
			row.setAttribute('type', 'button');
			const mark = el('span', 'sw-mark');
			if (r.glyph) mark.append(r.glyph.cloneNode(true));
			else if (r.kind === 'app') {
				// Its icon on a tile of its agent's colour (apps_ui.rs, app_tile).
				const tile = el('span', 'sw-app');
				tile.style.setProperty('--c', `var(--thread-${r.color})`);
				tile.append(icon(r.icon ?? 'gear'));
				mark.append(tile);
			} else mark.append(icon(r.kind === 'all' ? 'search' : (r.icon ?? 'gear')));
			row.append(mark);
			if (r.kind === 'message') {
				const col = el('span', 'sw-col');
				col.append(bolded('sw-text', r.title, r.marks), el('span', 'sw-line', r.when ? `${r.line} · ${r.when}` : r.line));
				row.append(col);
			} else if (r.kind === 'chat') {
				row.append(bolded('sw-title', r.title, r.marks), el('span', 'sw-line grow', `· ${r.line}`));
				if (r.when) row.append(el('span', 'sw-keys', r.when));
			} else if (r.kind === 'agent' || r.kind === 'app') {
				row.append(bolded('sw-name', r.title, r.marks), el('span', 'sw-line grow', r.line));
			} else if (r.kind === 'page') {
				row.append(bolded('sw-title', r.title, r.marks), el('span', 'sw-line grow', r.line));
			} else {
				row.append(bolded('sw-title grow', r.title, r.marks));
				if (r.keys) row.append(caps(r.keys));
			}
			row.addEventListener('click', () => take(r));
			// One light, which the pointer moves as the arrows do, without scrolling.
			row.addEventListener('mousemove', () => {
				const k = rows.indexOf(r);
				if (k !== lit) {
					lit = k;
					rows.forEach((x, j) => x.el!.classList.toggle('lit', j === lit));
				}
			});
			r.el = row;
			swList.append(row);
		}
		if (q && !sections.length) swList.prepend(el('div', 'sw-none', 'Nothing found'));
		rows = found;
		light(0);
	};
	const drawKeys = () => {
		const q = ksIn.value.trim().toLowerCase();
		ksList.replaceChildren();
		const all = shortcuts(mac).filter(
			([what, keys]) =>
				!q ||
				q.split(/\s+/).every((w) => new RegExp(`(^|\\s)${w.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}`).test(what.toLowerCase())) ||
				keys.toLowerCase().replace(/ /g, '').includes(q.replace(/ /g, '')),
		);
		if (!all.length) ksList.append(el('div', 'sw-none', 'Nothing found'));
		for (const [what, keys] of all) {
			const row = el('div', 'sw-row still');
			row.append(el('span', 'sw-title grow', what), el('span', 'sw-keys', keys));
			ksList.append(row);
		}
	};
	const take = (r: Row) => {
		if (r.kind !== 'message' && r.kind !== 'all') {
			const i = recent.indexOf(r.title);
			if (i >= 0) recent.splice(i, 1);
			recent.unshift(r.title);
		}
		show(sw, false);
		r.go();
	};
	const search = (where: 'current' | 'all', query = '') => show(sw, true, where, query);
	const show = (pop: HTMLElement, open: boolean, where?: 'current' | 'all', query = '') => {
		pop.hidden = !open;
		if (!open) return;
		chat.pause();
		const input = pop === sw ? swIn : ksIn;
		input.value = query;
		if (pop === sw) {
			scope = where;
			input.placeholder = where === 'current' ? 'Find in the chat' : where === 'all' ? 'Search every chat' : placeholder;
			show(ks, false);
			draw();
		} else {
			show(sw, false);
			drawKeys();
		}
		input.focus({ preventScroll: true });
	};
	swIn.addEventListener('input', draw);
	ksIn.addEventListener('input', drawKeys);
	// Search at the open sidebar's top opens the switcher, as Ctrl+K does (app.rs, whole_sidebar).
	app.querySelector<HTMLButtonElement>('[data-side-search]')?.addEventListener('click', () => show(sw, sw.hidden === true));
	for (const pop of [sw, ks]) {
		pop.addEventListener('pointerdown', (e) => {
			if (e.target === pop) show(pop, false);
		});
	}
	document.addEventListener('keydown', (e) => {
		const key = e.key.toLowerCase();
		if (key === 'f' && (e.ctrlKey || e.metaKey) && !e.altKey && app.matches(':focus-within')) {
			e.preventDefault();
			search(e.shiftKey ? 'all' : 'current', sw.hidden ? '' : swIn.value);
			return;
		}
		const held = (e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey;
		if (held && ['k', '/', ',', 'b'].includes(key) && app.matches(':hover, :focus-within')) {
			e.preventDefault();
			if (key === ',') {
				settings();
				return;
			}
			if (key === 'b') {
				chat.bar();
				return;
			}
			const pop = key === 'k' ? sw : ks;
			show(pop, pop.hidden === true);
			return;
		}
		const open = !sw.hidden ? sw : !ks.hidden ? ks : null;
		if (!open) return;
		if (e.key === 'Escape') show(open, false);
		else if (open === sw && e.key === 'ArrowDown') light(lit + 1);
		else if (open === sw && e.key === 'ArrowUp') light(lit - 1);
		else if (open === sw && e.key === 'Enter' && rows[lit]) take(rows[lit]);
		else return;
		e.preventDefault();
	});
}
