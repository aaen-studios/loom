// The shop's browse page (/shop), an author's page (/shop/AUTHOR) and the account page (/shop/account) on
// loom.rip. Each package is a card with its first example drawn by Weft's web renderer, from the view the
// shop drew when the version was uploaded.
import { call, message, type Answer } from './shop';

// Weft's web renderer: it sets window.weft. Only the shop's pages load it.
import '../../../design/weft.js';
declare const weft: { render: (view: unknown, root: HTMLElement, opts: { accent?: string; sound?: false }) => void };

type Summary = {
	name: string;
	author: string;
	verified: boolean;
	description: string;
	can_do: string[];
	capabilities?: { logic?: boolean; actions?: string[]; data?: string };
	installs: number;
	preview: { name: string; view?: unknown } | null;
};

type Version = { version: string; state: string; reason: string; why: string[]; created: number };
type Mine = { name: string; latest: string; installs: number; removed: boolean; versions: Version[] };
type Loom = { key: string; label: string; created: number };

export type Account = {
	handle?: string;
	// GitHub login and email address, once signed in (signed out, whether each way to sign in is on).
	github?: string | boolean;
	email?: string | boolean;
	packages?: Mine[];
	looms?: Loom[];
};

const SVG = 'http://www.w3.org/2000/svg';

function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls = '', text = ''): HTMLElementTagNameMap[K] {
	const e = document.createElement(tag);
	if (cls) e.className = cls;
	if (text) e.textContent = text;
	return e;
}

// A Lucide icon, by its paths.
function icon(paths: string, cls = 'i'): SVGSVGElement {
	const s = document.createElementNS(SVG, 'svg');
	s.setAttribute('viewBox', '0 0 24 24');
	s.setAttribute('aria-hidden', 'true');
	s.setAttribute('class', cls);
	s.innerHTML = paths;
	return s;
}

const VERIFIED =
	'<path d="M3.85 8.62a4 4 0 0 1 4.78-4.77 4 4 0 0 1 6.74 0 4 4 0 0 1 4.78 4.78 4 4 0 0 1 0 6.74 4 4 0 0 1-4.77 4.78 4 4 0 0 1-6.75 0 4 4 0 0 1-4.78-4.77 4 4 0 0 1 0-6.76Z"/><path d="m9 12 2 2 4-4"/>';
const TABLE = '<path d="M12 3v18"/><rect width="18" height="18" x="3" y="3" rx="2"/><path d="M3 9h18"/><path d="M3 15h18"/>';
const REPLY = '<path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/>';
const CPU =
	'<rect width="16" height="16" x="4" y="4" rx="2"/><rect width="6" height="6" x="9" y="9" rx="1"/><path d="M15 2v2M15 20v2M2 15h2M2 9h2M20 15h2M20 9h2M9 2v2M9 20v2"/>';
const LAPTOP =
	'<path d="M18 5a2 2 0 0 1 2 2v8.526a2 2 0 0 0 .212.897l1.068 2.127a1 1 0 0 1-.9 1.45H3.62a1 1 0 0 1-.9-1.45l1.068-2.127A2 2 0 0 0 4 15.526V7a2 2 0 0 1 2-2z"/><path d="M20.054 15.987H3.946"/>';

function initials(name: string): string {
	const short = name.split('/').pop() ?? name;
	const parts = short.split('-').filter(Boolean);
	return (parts.length > 1 ? parts[0][0] + parts[1][0] : short.slice(0, 2)).toUpperCase();
}

function installs(n: number): string {
	const short = n >= 1000 ? `${(n / 1000).toFixed(n >= 10000 ? 0 : 1).replace(/\.0$/, '')}k` : String(n);
	return `${short} install${n === 1 ? '' : 's'}`;
}

function day(at: number): string {
	return new Date(at).toLocaleDateString(undefined, { day: 'numeric', month: 'short' });
}

// What a package does beyond drawing, as one icon: logic, then actions, then data.
function does(p: Summary): { paths: string; label: string } | null {
	const c = p.capabilities;
	if (c?.logic) return { paths: CPU, label: 'Runs logic' };
	if (c?.actions?.length) return { paths: REPLY, label: 'Has actions' };
	if (c?.data && c.data !== 'none') return { paths: TABLE, label: 'Reads your tables' };
	return null;
}

// A package as a card: its first example drawn, then its name, description and the line under them.
function card(p: Summary, line: string): HTMLAnchorElement {
	const a = el('a', 'pkg-card');
	a.href = `/shop/${p.name}/`;
	const mini = el('div', 'mini');
	const drawn = el('div', 'drawn');
	mini.append(drawn);
	a.append(mini);
	const words = el('div', 'words');
	const top = el('span', 'top');
	const name = el('span', 'name', p.name.split('/').pop() ?? p.name);
	if (p.verified) name.append(icon(VERIFIED, 'i verified'));
	top.append(name);
	const what = does(p);
	if (what) {
		const i = icon(what.paths, 'i does');
		i.setAttribute('aria-label', what.label);
		i.removeAttribute('aria-hidden');
		top.append(i);
	}
	words.append(top);
	if (p.description) words.append(el('span', 'desc', p.description));
	words.append(el('span', 'line', line));
	a.append(words);
	// Drawn once it's on the page, since Weft lays a view out by the room it has.
	if (p.preview?.view) requestAnimationFrame(() => weft.render(p.preview!.view, drawn, { sound: false }));
	return a;
}

function grid(box: HTMLElement, list: Summary[], line: (p: Summary) => string) {
	for (const p of list) box.append(card(p, line(p)));
}

// /shop: search, the categories, most installed or newest, and the packages as cards.
export async function browsePage(view: HTMLElement): Promise<string | null> {
	const params = new URLSearchParams(location.search);
	const state = { q: params.get('q') ?? '', category: params.get('category') ?? '', newest: params.get('sort') === 'new', next: 0 as number | null };
	const cards = view.querySelector<HTMLElement>('[data-cards]')!;
	const pills = view.querySelector<HTMLElement>('[data-pills]')!;
	const sort = view.querySelector<HTMLButtonElement>('[data-sort]')!;
	const more = view.querySelector<HTMLButtonElement>('[data-more]')!;
	const empty = view.querySelector<HTMLElement>('[data-empty]')!;
	const search = view.querySelector<HTMLInputElement>('[data-search]')!;
	search.value = state.q;
	let asked = 0;
	const load = async (append: boolean): Promise<Answer> => {
		const n = ++asked;
		const q = new URLSearchParams();
		if (state.q) q.set('q', state.q);
		if (state.category) q.set('category', state.category);
		if (state.newest) q.set('sort', 'new');
		if (append && state.next) q.set('offset', String(state.next));
		const a = await call(`/packages?${q}`);
		if (n !== asked) return a;
		if (a.status !== 200) {
			empty.textContent = message(a);
			empty.hidden = false;
			return a;
		}
		const list = (a.body.packages ?? []) as Summary[];
		if (!append) cards.replaceChildren();
		grid(cards, list, (p) => `${p.author} · ${installs(p.installs)}`);
		state.next = typeof a.body.next === 'number' ? a.body.next : null;
		more.hidden = state.next === null;
		empty.textContent = state.q
			? `Nothing matches “${state.q}”.`
			: state.category
				? `Nothing in ${state.category[0].toUpperCase() + state.category.slice(1)} yet.`
				: 'The shop has no components yet.';
		empty.hidden = cards.children.length > 0;
		// The address keeps what's picked, so it can be shared and Back comes back to it.
		const shown = new URLSearchParams(q);
		shown.delete('offset');
		history.replaceState(null, '', `/shop/${shown.size ? `?${shown}` : ''}`);
		return a;
	};
	const first = await load(false);
	if (first.status !== 200) return message(first);

	const pill = (label: string, value: string) => {
		const b = el('button', 'pill', label);
		b.type = 'button';
		b.classList.toggle('on', value === state.category);
		b.addEventListener('click', () => {
			state.category = value;
			for (const p of pills.children) p.classList.toggle('on', p === b);
			void load(false);
		});
		pills.append(b);
	};
	pill('All', '');
	for (const c of (first.body.categories ?? []) as string[]) pill(c[0].toUpperCase() + c.slice(1), c);

	const sorted = () => (sort.textContent = state.newest ? 'Newest' : 'Most installed');
	sorted();
	sort.addEventListener('click', () => {
		state.newest = !state.newest;
		sorted();
		void load(false);
	});
	more.addEventListener('click', () => void load(true));
	let typing = 0;
	search.addEventListener('input', () => {
		clearTimeout(typing);
		typing = window.setTimeout(() => {
			state.q = search.value.trim();
			void load(false);
		}, 250);
	});
	return null;
}

// /shop/AUTHOR: their name, picture and packages.
export async function authorPage(view: HTMLElement, handle: string): Promise<string | null> {
	const a = await call(`/authors/${handle}`);
	if (a.status !== 200) return message(a);
	const b = a.body as { handle: string; name: string; picture: string; verified: boolean; packages: Summary[] };
	document.title = `${b.name || b.handle} · loom`;
	const face = view.querySelector<HTMLElement>('[data-face]')!;
	face.replaceChildren();
	if (b.picture) {
		const img = el('img');
		img.src = b.picture;
		img.alt = '';
		face.append(img);
	} else face.textContent = (b.name || b.handle).slice(0, 1).toUpperCase();
	const name = view.querySelector<HTMLElement>('[data-name]')!;
	name.textContent = b.name || b.handle;
	if (b.verified) name.append(icon(VERIFIED, 'i verified'));
	const total = b.packages.reduce((n, p) => n + p.installs, 0);
	const count = `${b.packages.length} package${b.packages.length === 1 ? '' : 's'}`;
	view.querySelector('[data-line]')!.textContent = [b.handle, count, installs(total)].join(' · ');
	const cards = view.querySelector<HTMLElement>('[data-cards]')!;
	cards.replaceChildren();
	grid(cards, b.packages, (p) => installs(p.installs));
	view.querySelector<HTMLElement>('[data-empty]')!.hidden = b.packages.length > 0;
	return null;
}

const STATES: Record<string, [string, string]> = {
	live: ['Live', 'ok'],
	review: ['In review', 'wait'],
	rejected: ['Rejected', 'bad'],
	removed: ['Taken down', 'bad'],
};

// The versions worth a row: the newest live one, and any newer that wait or were turned down.
function shown(p: Mine): Version[] {
	const out: Version[] = [];
	for (const v of p.versions) {
		out.push(v);
		if (v.state === 'live') break;
	}
	return out;
}

function row(lead: Element, title: string, sub: string, subBad: boolean, end: Element, href = ''): HTMLElement {
	const r = href ? el('a', 'acct-row') : el('div', 'acct-row');
	if (r instanceof HTMLAnchorElement) r.href = href;
	const words = el('div', 'words');
	words.append(el('span', 'title', title));
	if (sub) words.append(el('span', subBad ? 'sub bad' : 'sub', sub));
	r.append(lead, words, end);
	return r;
}

// /shop/account: the person's packages with where each version stands, the looms that publish as them,
// and Sign out.
export function accountPage(view: HTMLElement, me: Account) {
	const who = typeof me.github === 'string' && me.github ? `Signed in with GitHub as ${me.github}` : typeof me.email === 'string' && me.email ? `Signed in as ${me.email}` : `Signed in as ${me.handle}`;
	view.querySelector('[data-who]')!.textContent = who;
	view.querySelector<HTMLButtonElement>('[data-sign-out]')!.addEventListener('click', async () => {
		await call('/me/sign-out', {});
		location.href = '/shop/';
	});

	const pkgs = view.querySelector<HTMLElement>('[data-packages]')!;
	pkgs.replaceChildren();
	for (const p of me.packages ?? []) {
		for (const v of p.removed ? p.versions.slice(0, 1) : shown(p)) {
			const state = p.removed ? 'removed' : v.state;
			const [label, tone] = STATES[state] ?? [state, 'wait'];
			let sub = '';
			if (state === 'live') sub = installs(p.installs);
			else if (state === 'review') sub = v.why[0] ?? 'A person looks at it before it goes live.';
			else if (v.reason) sub = `${label}: ${v.reason}`;
			const mark = el('span', 'mark', initials(p.name));
			const href = state === 'live' ? `/shop/${p.name}/` : '';
			pkgs.append(row(mark, `${p.name} ${v.version}`, sub, state === 'rejected' || state === 'removed', el('span', `state ${tone}`, label), href));
		}
	}
	view.querySelector<HTMLElement>('[data-no-packages]')!.hidden = pkgs.children.length > 0;

	const looms = view.querySelector<HTMLElement>('[data-looms]')!;
	looms.replaceChildren();
	for (const l of me.looms ?? []) {
		const unlink = el('button', 'btn btn-quiet small', 'Unlink');
		unlink.type = 'button';
		const r = row(icon(LAPTOP, 'i loom'), l.label || 'A loom', `Linked ${day(l.created)}`, false, unlink);
		unlink.addEventListener('click', async () => {
			unlink.disabled = true;
			const a = await call('/me/looms/remove', { key: l.key });
			if (a.status === 200) r.remove();
			else unlink.disabled = false;
			view.querySelector<HTMLElement>('[data-no-looms]')!.hidden = looms.children.length > 0;
		});
		looms.append(r);
	}
	view.querySelector<HTMLElement>('[data-no-looms]')!.hidden = looms.children.length > 0;
}
