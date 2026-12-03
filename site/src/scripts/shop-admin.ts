// /shop/admin on loom.rip, for the shop's admins (docs/weft-spec.md, "Moderation"): the review queue,
// reports, packages, authors and the log, each from the shop's /shop/api/admin (shop/README.md). The
// shop works out everything shown here, the diffs and the drawn examples too; this only draws it.
import { call, message, type Answer } from './shop';

type Weft = { render: (view: unknown, root: HTMLElement, opts: { accent?: string; sound?: false }) => void };

type Waiting = { name: string; version: string; author: string; why: string[]; created: number };

type Line = { k: string; t: string };
type File = { file: string; state: string; lines?: Line[]; text?: string };

type Opened = {
	name: string;
	version: string;
	why: string[];
	findings: string[];
	can_do: string[];
	size: number;
	pictures: number;
	components: string[];
	examples: { name: string; view: unknown }[];
	before?: string;
	author: { handle?: string; packages: number; banned?: boolean };
	files: File[];
};

const ICONS: Record<string, string> = {
	check: '<path d="M20 6 9 17l-5-5"/>',
	alert: '<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"/><path d="M12 9v4"/><path d="M12 17h.01"/>',
};

// Weft's web renderer, as the instance draws views with it: it sets window.weft. This file is only
// loaded for /shop/admin, so the other shop pages don't carry it.
import '../../../design/weft.js';
declare const weft: Weft;

function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls = '', text = ''): HTMLElementTagNameMap[K] {
	const e = document.createElement(tag);
	if (cls) e.className = cls;
	if (text) e.textContent = text;
	return e;
}

function button(text: string, cls: string, act: (b: HTMLButtonElement) => void): HTMLButtonElement {
	const b = el('button', `btn small ${cls}`, text);
	b.type = 'button';
	b.addEventListener('click', () => act(b));
	return b;
}

function icon(name: string): SVGSVGElement {
	const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
	s.setAttribute('viewBox', '0 0 24 24');
	s.setAttribute('fill', 'none');
	s.setAttribute('stroke', 'currentColor');
	s.setAttribute('stroke-width', '1.8');
	s.setAttribute('stroke-linecap', 'round');
	s.setAttribute('stroke-linejoin', 'round');
	s.innerHTML = ICONS[name];
	return s;
}

function when(at: number): string {
	return new Date(at).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' });
}

// The two letters of a package's mark: habit-grid is HG.
function initials(name: string): string {
	const short = name.split('/').pop() ?? name;
	const parts = short.split('-').filter(Boolean);
	return (parts.length > 1 ? parts[0][0] + parts[1][0] : short.slice(0, 2)).toUpperCase();
}

function plural(n: number, one: string, many = `${one}s`): string {
	return `${n} ${n === 1 ? one : many}`;
}

let section: HTMLElement;

function said(text: string, bad = true) {
	const p = section.querySelector<HTMLElement>(':scope > [data-said]')!;
	p.textContent = text;
	p.classList.toggle('bad', bad);
	p.hidden = text.length === 0;
}

// Runs an admin action and, once it's done, `then`; a refusal is said under the page.
async function act(path: string, body: object, then: () => void, b?: HTMLButtonElement) {
	if (b) b.disabled = true;
	const a = await call(`/admin/${path}`, body);
	if (b) b.disabled = false;
	if (a.status !== 200) return said(message(a));
	said('');
	await counts();
	then();
}

// In place of `actions`, a reason to give and the button that sends it.
function reason(actions: HTMLElement, placeholder: string, label: string, send: (why: string, b: HTMLButtonElement) => void) {
	const kept = [...actions.childNodes];
	const input = el('input');
	input.placeholder = placeholder;
	const go = button(label, 'btn-quiet bad-text', (b) => {
		const why = input.value.trim();
		if (why) send(why, b);
		else input.focus();
	});
	const back = button('Cancel', 'btn-quiet', () => actions.replaceChildren(...kept));
	input.addEventListener('keydown', (e) => {
		if (e.key === 'Enter') go.click();
		if (e.key === 'Escape') back.click();
	});
	actions.replaceChildren(input, back, go);
	input.focus();
}

async function counts() {
	const a = await call('/admin/counts');
	if (a.status !== 200) return;
	for (const n of section.querySelectorAll<HTMLElement>('[data-count]')) {
		const c = Number(a.body[n.dataset.count!] ?? 0);
		n.textContent = String(c);
		n.hidden = c === 0;
	}
}

function failed(a: Answer, pane: HTMLElement) {
	pane.replaceChildren(el('p', 'empty', message(a)));
}

// --- The queue ---

async function queue(pick = 0) {
	const pane = section.querySelector<HTMLElement>('[data-pane="queue"]')!;
	const list = pane.querySelector<HTMLElement>('[data-list]')!;
	const open = pane.querySelector<HTMLElement>('[data-open]')!;
	const a = await call('/admin/queue');
	if (a.status !== 200) return failed(a, open);
	const versions = (a.body.versions ?? []) as Waiting[];
	list.replaceChildren();
	list.hidden = versions.length === 0;
	if (versions.length === 0) return open.replaceChildren(el('p', 'empty', 'Nothing waits for review.'));
	const items: HTMLButtonElement[] = [];
	versions.forEach((v) => {
		const b = el('button', 'item');
		b.type = 'button';
		const why = v.why[0] ?? '';
		b.append(el('b', '', `${v.name} ${v.version}`), el('span', /picture|flag|close to|declares/i.test(why) ? 'warn' : '', why));
		b.addEventListener('click', () => {
			for (const x of items) x.classList.toggle('on', x === b);
			opened(v, open);
		});
		items.push(b);
		list.append(b);
	});
	items[Math.min(pick, items.length - 1)].click();
}

function check(ok: boolean, text: string): HTMLElement {
	const d = el('div', `chk ${ok ? 'ok' : 'warn'}`);
	d.append(icon(ok ? 'check' : 'alert'), el('span', '', text));
	return d;
}

function code(lines: Line[]): HTMLElement {
	const c = el('div', 'code');
	for (const l of lines) {
		const kind = l.k === '+' ? 'add' : l.k === '-' ? 'del' : l.k === '@' ? 'gap' : '';
		c.append(el('div', kind, l.k === '@' ? `@@ ${l.t}` : `${l.k === ' ' ? ' ' : l.k} ${l.t}`));
	}
	return c;
}

async function opened(v: Waiting, open: HTMLElement) {
	const a = await call(`/admin/versions/${v.name}/${encodeURIComponent(v.version)}`);
	if (a.status !== 200) return failed(a, open);
	const d = a.body as unknown as Opened;
	const head = el('div', 'head');
	const who = el('div', 'who');
	const author = d.author.handle ?? v.author;
	who.append(
		el('b', '', `${d.name.split('/').pop()} ${d.version}`),
		el('span', '', [author, plural(d.author.packages, 'package'), d.before ? `${d.before} before this` : 'its first version'].join(' · ')),
	);
	const actions = el('div', 'actions');
	const done = () => queue();
	actions.append(
		button('Reject…', 'btn-quiet bad-text', () =>
			reason(actions, 'Why, for its author', 'Reject', (why, b) => act('reject', { name: d.name, version: d.version, reason: why }, done, b)),
		),
		button('Approve', 'btn-primary', (b) => act('approve', { name: d.name, version: d.version }, done, b)),
	);
	head.append(el('span', 'mark', initials(d.name)), who, actions);

	const checks = el('div', 'checks');
	checks.append(check(true, `weft.toml and ${plural(d.components.length, 'component')} build`));
	for (const w of d.why) checks.append(check(false, w));
	for (const f of d.findings) if (!d.why.includes(f)) checks.append(check(false, f));
	if (d.findings.length === 0) checks.append(check(true, 'What it calls matches what it declares'));
	checks.append(check(true, d.can_do.length ? d.can_do.join('; ') : 'Only draws'));
	checks.append(check(true, `${Math.max(1, Math.round(d.size / 1000))} KB, ${d.pictures ? plural(d.pictures, 'picture') : 'no pictures'}`));
	const preview = el('div', 'preview');
	const top = el('div', 'checks-row');
	top.append(checks, preview);

	const changed = d.files.filter((f) => f.state !== 'same');
	const seg = el('div', 'seg');
	const files = el('div', 'files');
	const count = el('span', 'file', changed.length ? plural(changed.length, 'file') + ' changed' : 'Nothing changed');
	const show = (all: boolean) => {
		for (const b of seg.children) b.classList.toggle('on', (b as HTMLElement).dataset.all === String(all));
		files.replaceChildren();
		for (const f of all ? d.files.filter((x) => x.state !== 'removed') : changed) {
			files.append(el('div', 'file', `${f.file}${all ? '' : ` · ${f.state}`}`));
			if (f.file.startsWith('pictures/')) {
				const img = el('img', 'picture');
				img.src = `/shop/api/admin/files/${d.name}/${encodeURIComponent(d.version)}/${f.file}`;
				img.alt = f.file;
				files.append(img);
			} else if (all) {
				files.append(code((f.text ?? '').split('\n').map((t) => ({ k: ' ', t }))));
			} else {
				files.append(code(f.lines ?? []));
			}
		}
	};
	for (const [label, all] of [
		['Changes', false],
		['All files', true],
	] as const) {
		const b = el('button', '', label);
		b.type = 'button';
		b.dataset.all = String(all);
		b.addEventListener('click', () => show(all));
		seg.append(b);
	}
	const tools = el('div', 'tools');
	tools.append(seg, count);
	show(false);
	open.replaceChildren(head, top, tools, files);
	const first = d.examples.find((e) => e.view);
	if (first) weft.render(first.view, preview, { sound: false });
	else preview.replaceChildren(el('span', 'quiet', 'Its example doesn’t draw'));
}

// --- Reports, packages, authors and the log ---

function row(main: string, line: string, tags: string[], actions: HTMLElement[]): HTMLElement {
	const r = el('div', 'row-item');
	const m = el('div', 'main');
	m.append(el('b', '', main), el('span', '', line));
	r.append(m);
	for (const t of tags) r.append(el('span', 'tag', t));
	const box = el('div', 'actions');
	box.append(...actions);
	r.append(box);
	return r;
}

async function rows(tab: string) {
	const pane = section.querySelector<HTMLElement>(`[data-pane="${tab}"]`)!;
	const a = await call(`/admin/${tab}`);
	if (a.status !== 200) return failed(a, pane);
	const again = () => rows(tab);
	const out: HTMLElement[] = [];
	if (tab === 'reports') {
		for (const r of (a.body.reports ?? []) as { id: number; name: string; version: string; reason: string; created: number; closed: number; outcome: string }[]) {
			const actions: HTMLElement[] = [];
			const item = row(`${r.name}${r.version ? ` ${r.version}` : ''}`, `${r.reason} · ${when(r.created)}`, r.closed ? [r.outcome || 'Closed'] : [], actions);
			if (!r.closed) {
				const box = item.querySelector<HTMLElement>('.actions')!;
				box.append(
					button('Take down…', 'btn-quiet bad-text', () =>
						reason(box, 'Why', 'Take down', (why, b) =>
							act('take-down', { name: r.name, version: r.version || '*', reason: why }, () => act('close-report', { id: r.id, outcome: 'Taken down' }, again), b),
						),
					),
					button('Close', 'btn-quiet', (b) => act('close-report', { id: r.id, outcome: 'Kept' }, again, b)),
				);
			}
			out.push(item);
		}
	} else if (tab === 'packages') {
		for (const p of (a.body.packages ?? []) as { name: string; author: string; latest: string; installs: number; listed: boolean; removed: boolean }[]) {
			const item = row(p.name, [p.latest || 'Nothing live', plural(p.installs, 'install')].join(' · '), p.removed ? ['Taken down'] : p.listed ? [] : ['Unlisted'], []);
			const box = item.querySelector<HTMLElement>('.actions')!;
			if (!p.removed) {
				box.append(
					button(p.listed ? 'Unlist' : 'List', 'btn-quiet', (b) => act('list', { name: p.name, listed: !p.listed }, again, b)),
					button('Take down…', 'btn-quiet bad-text', () => reason(box, 'Why', 'Take down', (why, b) => act('take-down', { name: p.name, version: '*', reason: why }, again, b))),
				);
			}
			out.push(item);
		}
	} else if (tab === 'authors') {
		const me = section.dataset.handle;
		for (const x of (a.body.authors ?? []) as { handle: string; name: string; github: string; email: string; verified: boolean; banned: boolean; admin: boolean; packages: number }[]) {
			const tags = [x.verified ? 'Verified' : '', x.banned ? 'Banned' : '', x.admin ? 'Admin' : ''].filter(Boolean);
			const item = row(x.handle, [x.name, x.github ? `GitHub ${x.github}` : x.email, plural(x.packages, 'package')].filter(Boolean).join(' · '), tags, []);
			const box = item.querySelector<HTMLElement>('.actions')!;
			box.append(button(x.verified ? 'Unverify' : 'Verify', 'btn-quiet', (b) => act('verify', { handle: x.handle, verified: !x.verified }, again, b)));
			if (x.handle !== me) {
				box.append(
					x.banned
						? button('Let back', 'btn-quiet', (b) => act('ban', { handle: x.handle, banned: false }, again, b))
						: button('Ban…', 'btn-quiet bad-text', () => reason(box, 'Why', 'Ban', (why, b) => act('ban', { handle: x.handle, banned: true, reason: why }, again, b))),
				);
			}
			out.push(item);
		}
	} else {
		for (const l of (a.body.log ?? []) as { at: number; who: string; what: string; target: string; why: string }[]) {
			out.push(row(`${l.what[0].toUpperCase()}${l.what.slice(1)} ${l.target}`, [l.who, when(l.at), l.why].filter(Boolean).join(' · '), [], []));
		}
	}
	const empty: Record<string, string> = { reports: 'No reports.', packages: 'No packages yet.', authors: 'No authors yet.', log: 'Nothing yet.' };
	pane.replaceChildren(...(out.length ? out : [el('p', 'empty', empty[tab])]));
}

function tab(name: string) {
	for (const b of section.querySelectorAll<HTMLElement>('[data-tab]')) b.classList.toggle('on', b.dataset.tab === name);
	for (const p of section.querySelectorAll<HTMLElement>('[data-pane]')) p.hidden = p.dataset.pane !== name;
	said('');
	history.replaceState(null, '', name === 'queue' ? '/shop/admin' : `/shop/admin?tab=${name}`);
	if (name === 'queue') queue();
	else rows(name);
}

export function admin(view: HTMLElement, handle: string) {
	section = view;
	section.dataset.handle = handle;
	document.querySelector('.wrap.shop')?.classList.add('wide');
	for (const b of section.querySelectorAll<HTMLElement>('[data-tab]')) b.addEventListener('click', () => tab(b.dataset.tab!));
	counts();
	const asked = new URLSearchParams(location.search).get('tab') ?? 'queue';
	tab(section.querySelector(`[data-tab="${asked}"]`) ? asked : 'queue');
}
