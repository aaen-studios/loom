// loom.rip/stats/: loom-stats' summary (stats/README.md) drawn as the page in src/pages/stats.astro
// lays it out. People downloading loom a day and instances reporting a day are each a line with
// its area washed under it, a crosshair and the day's number on hover; each file is a card with its
// total and a sparkline; and yesterday's instances are split by kind and by version. 7, 30 or 90
// days, from the 90 the summary gives.

interface Report {
	version: string;
	os: string;
	kind: string;
	reports: number;
}

interface Day {
	day: string;
	downloads: Record<string, Record<string, number>>;
	bots: Record<string, number>;
	reports: { total: number; by: Report[] };
}

interface Summary {
	days: Day[];
}

// The files a download link names (stats/count.calx, ASSETS), each a card even with none.
const FILES = ['loom-setup.exe', 'loom-mac.dmg', 'loom-linux-x86_64.AppImage', 'loom-linux-x86_64.tar.gz', 'loom-linux-aarch64.AppImage', 'loom-linux-aarch64.tar.gz', 'install.sh', 'loom-linux', 'loom-linux-arm64', 'loom-macos', 'loom-windows.exe'];
// Each kind of instance, in the order of the page's colours.
const KINDS: [string, string, string][] = [
	['desktop', 'Desktop', '--c1'],
	['server', 'Server', '--c2'],
	['ios', 'iPhone', '--c3'],
	['web', 'Web', '--c4'],
];
// The versions shown by name; the rest are one row.
const VERSIONS = 3;

const NS = 'http://www.w3.org/2000/svg';

const sum = (values: number[]) => values.reduce((a, b) => a + b, 0);
const whole = (n: unknown) => (typeof n === 'number' && Number.isFinite(n) && n > 0 ? n : 0);

function count(n: number): string {
	return n >= 10000 ? `${(n / 1000).toFixed(1).replace(/\.0$/, '')}K` : n.toLocaleString('en-US');
}

function date(day: string): string {
	return new Date(`${day}T00:00:00Z`).toLocaleDateString('en-GB', { day: 'numeric', month: 'short', timeZone: 'UTC' });
}

function people(d: Day, file?: string): number {
	const files = file ? [file] : Object.keys(d.downloads ?? {});
	return sum(files.map((f) => sum(Object.values(d.downloads?.[f] ?? {}).map(whole))));
}

function svg(tag: string, attrs: Record<string, string | number>, parent?: Element): SVGElement {
	const e = document.createElementNS(NS, tag);
	for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, String(v));
	parent?.appendChild(e);
	return e;
}

// Round steps for the axis, up to the first at or above `max`, four or so of them.
function ticks(max: number): number[] {
	const steps = [1, 2, 5, 10, 20, 25, 50, 100, 200, 250, 500, 1000, 2000, 2500, 5000, 10000, 20000, 50000, 100000];
	const step = steps.find((s) => Math.max(max, 1) / s <= 4) ?? steps[steps.length - 1];
	const out = [0];
	while (out[out.length - 1] < max) out.push(out[out.length - 1] + step);
	if (out.length === 1) out.push(step);
	return out;
}

// A day's line: the axis, the line with its area, the last day's number at its end, and on hover a
// crosshair and that day's number. `noun` names what's counted, for the hover and for screen readers.
function line(box: HTMLElement, days: string[], values: number[], colour: string, height: number, noun: [string, string]) {
	box.replaceChildren();
	const width = Math.max(box.clientWidth, 240);
	const t = ticks(Math.max(...values));
	const top = t[t.length - 1];
	const left = 8 + 7 * String(top).length;
	const bottom = 22;
	const n = values.length;
	const band = (width - left) / n;
	const x = (i: number) => left + (i + 0.5) * band;
	const y = (v: number) => height - bottom - (v / top) * (height - bottom - 8);
	const total = sum(values);
	const root = svg('svg', { width, height, role: 'img', 'aria-label': `${total.toLocaleString('en-US')} ${total === 1 ? noun[0] : noun[1]} in ${n} days, ${values[n - 1]} on ${date(days[n - 1])}` });
	for (const v of t) {
		svg('line', { x1: left, x2: width, y1: y(v), y2: y(v), class: v === 0 ? 'base' : 'grid', 'stroke-width': 1 }, root);
		svg('text', { x: left - 8, y: y(v) + 4, 'text-anchor': 'end', class: 'tick' }, root).textContent = String(v);
	}
	const marks = n > 2 ? [0, Math.round((n - 1) / 3), Math.round((2 * (n - 1)) / 3), n - 1] : [0, n - 1];
	for (const i of new Set(marks)) {
		const anchor = i === 0 ? 'start' : i === n - 1 ? 'end' : 'middle';
		svg('text', { x: i === 0 ? left : i === n - 1 ? width : x(i), y: height - 4, 'text-anchor': anchor, class: 'tick' }, root).textContent = date(days[i]);
	}
	const points = values.map((v, i) => `${x(i)},${y(v)}`);
	svg('path', { d: `M${x(0)},${y(0)}L${points.join('L')}L${x(n - 1)},${y(0)}Z`, fill: `var(${colour})`, 'fill-opacity': 0.1 }, root);
	svg('path', { d: `M${points.join('L')}`, fill: 'none', stroke: `var(${colour})`, 'stroke-width': 2, 'stroke-linejoin': 'round', 'stroke-linecap': 'round' }, root);
	svg('circle', { cx: x(n - 1), cy: y(values[n - 1]), r: 4.5, fill: `var(${colour})`, class: 'ring', 'stroke-width': 2 }, root);
	svg('text', { x: x(n - 1) - 10, y: y(values[n - 1]) - 10, 'text-anchor': 'end', class: 'last' }, root).textContent = values[n - 1].toLocaleString('en-US');
	const cross = svg('line', { y1: 8, y2: height - bottom, class: 'cross', 'stroke-width': 1, visibility: 'hidden' }, root);
	const dot = svg('circle', { r: 4.5, fill: `var(${colour})`, class: 'ring', 'stroke-width': 2, visibility: 'hidden' }, root);
	box.appendChild(root);
	const tip = document.createElement('div');
	tip.className = 'tip';
	tip.hidden = true;
	box.appendChild(tip);
	const hide = () => {
		tip.hidden = true;
		cross.setAttribute('visibility', 'hidden');
		dot.setAttribute('visibility', 'hidden');
	};
	root.addEventListener('pointerleave', hide);
	root.addEventListener('pointermove', (e) => {
		const at = (e as PointerEvent).clientX - root.getBoundingClientRect().left;
		if (at < left) return hide();
		const i = Math.min(n - 1, Math.max(0, Math.floor((at - left) / band)));
		cross.setAttribute('x1', String(x(i)));
		cross.setAttribute('x2', String(x(i)));
		cross.setAttribute('visibility', 'visible');
		dot.setAttribute('cx', String(x(i)));
		dot.setAttribute('cy', String(y(values[i])));
		dot.setAttribute('visibility', 'visible');
		tip.innerHTML = '';
		const b = document.createElement('b');
		b.textContent = values[i].toLocaleString('en-US');
		const s = document.createElement('span');
		s.textContent = ` ${values[i] === 1 ? noun[0] : noun[1]} · ${date(days[i])}`;
		tip.append(b, s);
		tip.hidden = false;
		const w = tip.offsetWidth;
		tip.style.left = `${Math.min(width - w / 2, Math.max(w / 2, x(i)))}px`;
		tip.style.top = `${Math.max(0, y(values[i]) - 44)}px`;
	});
}

function spark(values: number[]): SVGElement {
	const width = 110;
	const height = 34;
	const max = Math.max(...values, 1);
	const n = values.length;
	const x = (i: number) => (n === 1 ? width / 2 : (i / (n - 1)) * (width - 6) + 3);
	const y = (v: number) => height - 3 - (v / max) * (height - 6);
	const root = svg('svg', { width, height, 'aria-hidden': 'true' });
	const points = values.map((v, i) => `${x(i)},${y(v)}`);
	svg('path', { d: `M${x(0)},${height}L${points.join('L')}L${x(n - 1)},${height}Z`, fill: 'var(--c1)', 'fill-opacity': 0.1 }, root);
	svg('path', { d: `M${points.join('L')}`, fill: 'none', stroke: 'var(--c1)', 'stroke-width': 1.6, 'stroke-linejoin': 'round' }, root);
	svg('circle', { cx: x(n - 1), cy: y(values[n - 1]), r: 3, fill: 'var(--c1)' }, root);
	return root;
}

function element(tag: string, cls: string, text?: string): HTMLElement {
	const e = document.createElement(tag);
	if (cls) e.className = cls;
	if (text !== undefined) e.textContent = text;
	return e;
}

function files(box: HTMLElement, shown: Day[]) {
	const cards = FILES.map((f) => ({ f, daily: shown.map((d) => people(d, f)) }))
		.map((c) => ({ ...c, total: sum(c.daily) }))
		.sort((a, b) => b.total - a.total);
	box.replaceChildren(
		...cards.map((c) => {
			const card = element('div', 'card');
			const row = element('div', 'row');
			row.append(element('span', 'n', c.total.toLocaleString('en-US')), spark(c.daily));
			card.append(element('div', 'file', c.f), row);
			return card;
		}),
	);
}

function kinds(box: HTMLElement, day: Day | undefined) {
	const counts = KINDS.map(([k]) => sum((day?.reports?.by ?? []).filter((r) => r.kind === k).map((r) => whole(r.reports))));
	const total = sum(counts);
	const legend = element('div', 'legend');
	const track = element('div', total > 0 ? 'track' : 'track empty');
	KINDS.forEach(([, name, colour], i) => {
		const key = element('span', 'key');
		const swatch = element('i', '');
		swatch.style.background = `var(${colour})`;
		key.append(swatch, document.createTextNode(name));
		legend.append(key);
		if (counts[i] > 0) {
			const part = element('i', '');
			part.style.flex = String(counts[i]);
			part.style.background = `var(${colour})`;
			track.append(part);
		}
	});
	const values = element('div', 'values', KINDS.map(([, name], i) => `${name} ${counts[i].toLocaleString('en-US')}`).join(' · '));
	box.replaceChildren(legend, track, values);
}

function versions(box: HTMLElement, day: Day | undefined) {
	const by = new Map<string, number>();
	for (const r of day?.reports?.by ?? []) by.set(r.version, (by.get(r.version) ?? 0) + whole(r.reports));
	const rows = [...by.entries()].sort((a, b) => b[1] - a[1] || b[0].localeCompare(a[0], 'en', { numeric: true }));
	const named = rows.slice(0, VERSIONS);
	const rest = sum(rows.slice(VERSIONS).map((r) => r[1]));
	if (rest > 0) named.push(['Older', rest]);
	if (named.length === 0) {
		box.replaceChildren(element('p', 'empty-note', 'No reports yesterday.'));
		return;
	}
	const most = Math.max(...named.map((r) => r[1]));
	const list = element('div', 'rows');
	for (const [name, n] of named) {
		const row = element('div', 'version');
		const bar = element('div', 'bar');
		bar.style.width = `${(n / most) * 100}%`;
		const cell = element('div', '');
		cell.append(bar);
		row.append(element('span', 'name', name), cell, element('span', 'count', n.toLocaleString('en-US')));
		list.append(row);
	}
	box.replaceChildren(list);
}

export async function stats() {
	const page = document.querySelector<HTMLElement>('.stats');
	if (!page) return;
	const parts = [...page.querySelectorAll<HTMLElement>('[data-part]')];
	const failed = () => {
		parts.forEach((p) => (p.hidden = true));
		page.querySelector<HTMLElement>('[data-none]')!.hidden = false;
	};
	let all: Day[];
	try {
		const res = await fetch('/t/v1/summary', { headers: { Accept: 'application/json' } });
		if (!res.ok) return failed();
		all = ((await res.json()) as Summary).days ?? [];
	} catch {
		return failed();
	}
	if (all.length === 0) return failed();
	let days = 90;
	const draw = () => {
		const shown = all.slice(-days);
		const labels = shown.map((d) => d.day);
		const downloads = shown.map((d) => people(d));
		const bots = sum(shown.map((d) => sum(Object.values(d.bots ?? {}).map(whole))));
		page.querySelector('[data-note="downloads"]')!.textContent = `${count(sum(downloads))} in ${days} days · ${count(bots)} bot requests not counted`;
		line(page.querySelector('[data-chart="downloads"]')!, labels, downloads, '--c1', 200, ['person', 'people']);
		files(page.querySelector('[data-files]')!, shown);
		const instances = shown.map((d) => whole(d.reports?.total));
		const yesterday = all.length > 1 ? all[all.length - 2] : undefined;
		page.querySelector('[data-note="instances"]')!.textContent = `${whole(yesterday?.reports?.total).toLocaleString('en-US')} yesterday`;
		line(page.querySelector('[data-chart="instances"]')!, labels, instances, '--c3', 180, ['instance', 'instances']);
		kinds(page.querySelector('[data-kinds]')!, yesterday);
		versions(page.querySelector('[data-versions]')!, yesterday);
	};
	const buttons = [...page.querySelectorAll<HTMLButtonElement>('[data-days]')];
	for (const b of buttons) {
		b.addEventListener('click', () => {
			days = Number(b.dataset.days);
			buttons.forEach((o) => o.setAttribute('aria-checked', String(o === b)));
			draw();
		});
	}
	draw();
	let width = page.clientWidth;
	new ResizeObserver(() => {
		if (page.clientWidth === width) return;
		width = page.clientWidth;
		draw();
	}).observe(page);
}
