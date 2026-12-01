// The app's keyboard shortcuts in the live copy (PLAN.md, "Keyboard shortcuts"; the app's
// desktop/src/switcher_ui.rs, model/switcher.rs and model/shortcuts.rs): Ctrl+K opens the quick
// switcher, a wide palette over a scrim that finds the agents, the chats and the messages, and
// Ctrl+/ the list of every shortcut. ⌘ on a Mac.

/** How well `text` answers `query`, best first, as the app ranks them (model/switcher.rs, rank). */
function rank(text: string, query: string): number | null {
	const t = text.trim().toLowerCase();
	const q = query.trim().toLowerCase();
	if (!q || !t) return null;
	const words = q.split(/\s+/);
	const starts = (w: string) => new RegExp(`(^|[^\\p{L}\\p{N}])${w.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}`, 'u').test(t);
	if (t === q) return 0;
	if (t.startsWith(q)) return 1;
	if (words.every(starts)) return 2;
	if (t.includes(q)) return 3;
	if (words.every((w) => t.includes(w))) return 4;
	return null;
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

const el = (tag: string, cls: string, text?: string) => {
	const e = document.createElement(tag);
	e.className = cls;
	if (text !== undefined) e.textContent = text;
	return e;
};

/** A row: its group, words, and what's drawn at its start (an agent's thread colour, or a group chat's weave). */
type Row = { group: string; title: string; line: string; when?: string; color?: string; weave?: Element; go: () => void; el?: HTMLElement };

/** What the demo knows of its messages: their words, who said them, and opening one's chat at it. */
type Chats = { words: (row: HTMLElement) => string; who: (row: HTMLElement) => string; open: (row: HTMLElement) => void };

export function keysIn(app: HTMLElement, chat: Chats) {
	const mac = document.documentElement.dataset.os === 'mac';
	const sw = app.querySelector<HTMLElement>('[data-switcher]')!;
	const swIn = sw.querySelector<HTMLInputElement>('input')!;
	const swList = sw.querySelector<HTMLElement>('[data-switch-list]')!;
	const ks = app.querySelector<HTMLElement>('[data-shortcuts]')!;
	const ksIn = ks.querySelector<HTMLInputElement>('input')!;
	const ksList = ks.querySelector<HTMLElement>('[data-keys-list]')!;
	let rows: Row[] = [];
	let lit = 0;

	const colorOf = (name: string) =>
		app.querySelector<SVGElement>(`.side [data-agent="${name}"] svg[data-thread]`)?.dataset.color;
	// The agents as the sidebar shows them, with what each is for.
	const agents = (): Row[] =>
		[...app.querySelectorAll<HTMLElement>('.side .tile[data-agent], .side .agent[data-agent]')].map((a) => ({
			group: 'Agents',
			title: a.dataset.agent!,
			line: a.dataset.for ?? '',
			color: colorOf(a.dataset.agent!),
			go: () => a.click(),
		}));
	const chats = (): Row[] =>
		[...app.querySelectorAll<HTMLElement>('.side [data-room]')].map((r) => ({
			group: 'Chats',
			title: r.dataset.room!,
			line: 'Group chat',
			when: 'just now',
			weave: r.querySelector('.weave') ?? undefined,
			go: () => r.click(),
		}));
	// The messages with every word of what's typed, as messages.search finds them: the words
	// around the first, and who said it and when.
	const messages = (q: string): Row[] => {
		const words = q.toLowerCase().split(/\s+/).filter(Boolean);
		if (q.trim().length < 2) return [];
		const out: Row[] = [];
		for (const m of app.querySelectorAll<HTMLElement>('.msgs .row[data-msg]:not(.unsent)')) {
			const text = chat.words(m);
			const low = text.toLowerCase();
			if (!text || !words.every((w) => low.includes(w))) continue;
			const at = Math.max(0, low.indexOf(words[0]) - 24);
			out.push({
				group: 'Messages',
				title: (at > 0 ? '…' : '') + text.slice(at, at + 90),
				line: chat.who(m),
				when: m.dataset.when,
				color: colorOf(chat.who(m)),
				go: () => chat.open(m),
			});
			if (out.length === 5) break;
		}
		return out;
	};

	const light = (i: number) => {
		lit = rows.length ? (i + rows.length) % rows.length : 0;
		rows.forEach((r, k) => r.el!.classList.toggle('lit', k === lit));
		rows[lit]?.el!.scrollIntoView({ block: 'nearest' });
	};
	const draw = () => {
		const q = swIn.value.trim();
		let found: Row[];
		if (!q) found = [...agents().slice(0, 5), ...chats()];
		else {
			const ranked = (list: Row[], by: (r: Row) => number | null) =>
				list
					.map((r, i) => [by(r), i, r] as const)
					.filter(([s]) => s !== null)
					.sort((a, b) => a[0]! - b[0]! || a[1] - b[1])
					.map(([, , r]) => r)
					.slice(0, 5);
			found = [
				...ranked(agents(), (a) => rank(a.title, q) ?? (rank(a.line, q) === null ? null : rank(a.line, q)! + 10)),
				...ranked(chats(), (c) => rank(c.title, q)),
				...messages(q),
			];
		}
		const search = shortcuts(mac).find(([w]) => w === 'Search every chat')![1];
		if (q) found.push({ group: '', title: `Search every chat for “${q}”`, line: search, go: () => {} });
		swList.replaceChildren();
		let group = '';
		for (const r of found) {
			if (r.group && r.group !== group) swList.append(el('div', 'sw-group', (group = r.group)));
			const row = el('button', `sw-row${r.group ? '' : ' sw-all'}`);
			row.setAttribute('type', 'button');
			const mark = el('span', 'sw-mark');
			if (r.weave) mark.append(r.weave.cloneNode(true));
			else if (r.color) {
				mark.append(el('span', 'sw-thread'));
				mark.style.setProperty('--c', `var(--thread-${r.color})`);
			} else if (!r.group) mark.append(swIn.previousElementSibling!.cloneNode(true));
			row.append(mark);
			if (r.group === 'Messages') {
				const col = el('span', 'sw-col');
				col.append(el('span', 'sw-text', r.title), el('span', 'sw-line', r.when ? `${r.line} · ${r.when}` : r.line));
				row.append(col);
			} else if (r.group === 'Chats') {
				row.append(el('span', 'sw-title', r.title), el('span', 'sw-line grow', `· ${r.line}`));
				if (r.when) row.append(el('span', 'sw-keys', r.when));
			} else if (r.group === 'Agents') {
				row.append(el('span', 'sw-name', r.title), el('span', 'sw-line grow', r.line));
			} else {
				row.append(el('span', 'sw-title grow', r.title), el('span', 'sw-keys', r.line));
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
		if (q && found.length === 1) swList.prepend(el('div', 'sw-none', 'Nothing found'));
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
		show(sw, false);
		r.go();
	};
	const show = (pop: HTMLElement, open: boolean) => {
		pop.hidden = !open;
		if (!open) return;
		const input = pop === sw ? swIn : ksIn;
		input.value = '';
		if (pop === sw) {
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
	for (const pop of [sw, ks]) {
		pop.addEventListener('pointerdown', (e) => {
			if (e.target === pop) show(pop, false);
		});
	}
	document.addEventListener('keydown', (e) => {
		const key = e.key.toLowerCase();
		const held = (e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey;
		if (held && (key === 'k' || key === '/') && app.matches(':hover, :focus-within')) {
			e.preventDefault();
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
