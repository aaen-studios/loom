// Agents' threads and servers' yarn, drawn as the desktop app draws them: a port of
// desktop/src/thread.rs, with the numbers from design/tokens.toml ([thread.motion.*]). A thread is
// one line whose movement says what its agent is doing. It only bends, twists and curls; nothing
// is ever added to it. It never jumps either: a new mood eases in over 0.7 seconds.
//
// Every thread on a page shares one animation loop, which runs only while a thread on screen is
// moving and the tab is visible. With reduced motion, each keeps its shape and holds still.

import shapes from '../../../design/generated/shapes.json';
import contours from '../../../design/loops.json';

export const characters = Object.keys(contours);
export const strands = Object.keys(shapes);
export type Look = string | number[][];

export function automaticFace(name: string) {
	return characters.find(c => c.toLowerCase() === name.toLowerCase()) ??
		characters[Number(seedOf(name) % BigInt(characters.length))];
}

export function loopPath(name: string, beat: number, shut: boolean, large = false) {
	const body = contours[name as keyof typeof contours] ?? contours.Juniper;
	const path = body.map(([kind, ...v]) => {
		for (let i = 0; i < v.length; i += 2) v[i] += Math.max(0, -v[i + 1] - 20) * beat * 0.15;
		return 'MLQC'[kind] + v.join(' ');
	}).join('');
	const tail = large
		? `C-29 34 -50 31 -47 10Q-47 ${4 + beat * 4} -48 ${-2 + beat * 11}`
		: `C-31 26 -33 39 -9 39Q7 40 ${17 + beat * 9} ${37 + beat * 3}`;
	const eyes = [-10.5, 10.5].map((side) => {
		const x = side + beat * 4;
		return shut ? `M${x - 4.5} 0q4.5 5.5 9 0` : `M${x} -4.1v8.2`;
	}).join('');
	return `${path}M-30 8${tail}${eyes}`;
}

export function lookPath(look: Look, large = false, beat = 0, shut = false) {
	const points = typeof look === 'string' ? shapes[look as Shape] : look;
	return points ? `M${points.map(([x,y]) => `${x * 41} ${y * 41}`).join('L')}` : loopPath(look as string,beat,shut,large);
}

export type Mood = 'idle' | 'thinking' | 'writing' | 'tool' | 'waiting' | 'failed';

/** The eight shapes an agent's thread can take in the sidebar (shared/shape.calx). */
export type Shape = keyof typeof shapes;

const NS = 'http://www.w3.org/2000/svg';
/** How far a shape's moods bend it in a row, in pixels (thread.rs, SHAPE_ROOM). */
const SHAPE_ROOM = 1;
/** A row's thread's height (thread.rs, STRAND_H). A shape in a taller box, as on a pinned agent's tile, is drawn thicker and bends as much more. */
const STRAND_H = 22;
const TAU = Math.PI * 2;
const PI = Math.PI;
const EASE = 0.7;
const SNAP = 1.2;

const motion = {
	idle: { amplitude: 0.035, speed: 0.12 },
	thinking: { loopSpeed: 0.22, amplitude: 0.06 },
	writing: { wavelength: 15, speed: 1.9, amplitude: 0.28 },
	tool: { slideSpeed: 1.4, amplitude: 0.31 },
	waiting: { bobSpeed: 2.6, tugEvery: 3.9 },
	snap: { amplitude: 0.34, damping: 5, frequency: 28 },
	pluck: { amplitude: 0.32, damping: 3.2, frequency: 34 },
};
const PLUCK = 2;
const stroke = { small: 1.6, large: 2.2 };

const reduced = typeof matchMedia === 'function' ? matchMedia('(prefers-reduced-motion: reduce)') : undefined;
const t0 = performance.now();
/** One clock for every thread, so they move together. */
export const now = () => (performance.now() - t0) / 1000;

const ease = (x: number) => {
	const c = Math.min(1, Math.max(0, x));
	return c * c * (3 - 2 * c);
};
const fract = (x: number) => x - Math.floor(x);

/** The loop a thread curls into, r pixels round, centred at c along it. */
function curl(u: number, c: number, r: number, width: number): [number, number] {
	if (r <= 0 || width <= 0) return [0, 0];
	const span = Math.min((r * 2.2) / width, 0.9);
	const s = (u - c) / span + 0.5;
	if (s < 0 || s > 1) return [0, 0];
	const e = Math.sin(PI * s);
	return [r * Math.sin(TAU * s) * e, r * (1 - Math.cos(TAU * s)) * e * 0.5];
}

/** Where a thread in mood is at u (0 to 1 along it): pushed along it, and up, in pixels. */
function bend(mood: Mood, u: number, width: number, room: number, t: number, sinceSnap: number): [number, number] {
	const x = u * width;
	const loopR = Math.min(room * 0.9, width * 0.18);
	let up = 0;
	switch (mood) {
		case 'idle': {
			const base = Math.sin(TAU * (u * 1.3 + t * motion.idle.speed)) * motion.idle.amplitude * 2;
			const snap =
				sinceSnap < SNAP
					? motion.snap.amplitude * 2 * Math.exp(-motion.snap.damping * sinceSnap) * Math.sin(TAU * (motion.snap.frequency / 10) * sinceSnap) * Math.sin(PI * u)
					: 0;
			up = base + snap;
			break;
		}
		case 'thinking': {
			const head = 0.15 + 0.7 * fract(t * motion.thinking.loopSpeed);
			const [back, lift] = curl(u, head, loopR * 0.8, width);
			const wave = Math.sin(TAU * (u * 2 - t * 0.35)) * motion.thinking.amplitude * 4;
			return [back, wave * room + lift];
		}
		case 'writing':
			up = Math.sin(TAU * (x / motion.writing.wavelength - t * motion.writing.speed)) * motion.writing.amplitude * 2.4;
			break;
		case 'tool': {
			const swell = Math.sin(PI * fract(u - t * motion.tool.slideSpeed * 0.5));
			const wavelength = Math.max(room * 1.2, 7);
			up = Math.sin(TAU * (x / wavelength - t * motion.tool.slideSpeed * 2)) * swell * motion.tool.amplitude * 1.6;
			break;
		}
		case 'waiting': {
			const tug = t % motion.waiting.tugEvery < 0.25;
			const breath = 0.85 + 0.15 * Math.sin((TAU * t * motion.waiting.bobSpeed) / 4);
			return curl(u, 0.5, loopR * breath * (tug ? 0.8 : 1), width);
		}
		case 'failed':
			up = -0.55 * u * u;
			break;
	}
	return [0, up * room];
}

/** A shape's points with one more between each two, on a curve through them (thread.rs, finer). */
function finer(p: number[][]): number[][] {
	const out: number[][] = [];
	for (let i = 0; i < p.length; i++) {
		out.push(p[i]);
		if (i + 1 < p.length) {
			const [p0, p1, p2, p3] = [p[Math.max(i - 1, 0)], p[i], p[i + 1], p[Math.min(i + 2, p.length - 1)]];
			out.push([(-p0[0] + 9 * p1[0] + 9 * p2[0] - p3[0]) / 16, (-p0[1] + 9 * p1[1] + 9 * p2[1] - p3[1]) / 16]);
		}
	}
	return out;
}

/** A coordinate as the path takes it: a tenth of a pixel is finer than the eye sees at this size. */
const at = (x: number) => Math.round(x * 10) / 10;

/** A shape fitted into its box: what doesn't change from frame to frame. */
interface Fitted {
	w: number;
	h: number;
	base: number[][];
	along: number[];
	length: number;
	tangent: number[][];
}

export interface ThreadOptions {
	w: number;
	h: number;
	/** The thread's colour: sky, mint, apricot, … from the tokens. */
	color: string;
	mood?: Mood;
	/** The shape it takes in the sidebar, or none for the plain thread. */
	shape?: Shape;
}

export class Thread {
	readonly svg: SVGSVGElement;
	w: number;
	h: number;
	color: string;
	private from: Mood;
	private to: Mood;
	private at = -99;
	private snapAt = -99;
	private pluckAt = -99;
	private pluckAmp = 1;
	private path: SVGPathElement;
	private outline?: number[][];
	private fitted?: Fitted;
	private width = '';
	visible = true;
	/** Drawn while it moves, and once more when it comes to rest or back into view. */
	stale = true;

	constructor(svg: SVGSVGElement, o: ThreadOptions) {
		this.svg = svg;
		this.w = o.w;
		this.h = o.h;
		this.color = o.color;
		this.outline = o.shape && shapes[o.shape] ? finer(shapes[o.shape]) : undefined;
		this.from = this.to = o.mood ?? 'idle';
		svg.setAttribute('viewBox', `0 0 ${o.w} ${o.h}`);
		svg.setAttribute('fill', 'none');
		this.path = document.createElementNS(NS, 'path');
		this.path.setAttribute('stroke-linejoin', 'round');
		if (svg.dataset.loop) {
			svg.setAttribute('viewBox', '-50 -50 100 100');
			this.path.setAttribute('stroke-linecap', 'round');
			this.path.setAttribute('stroke-width', '6.8');
		}
		svg.append(this.path);
		// The colour is the token's variable, so it follows the theme by itself.
		this.path.style.stroke = `var(--thread-${o.color})`;
		loop.add(this);
	}

	get mood() {
		return this.to;
	}

	character(look: Look) {
		this.svg.dataset.loop = typeof look === 'string' ? look : 'drawn';
		const points = typeof look === 'string' ? shapes[look as Shape] : look;
		this.outline = points ? finer(points) : undefined;
		this.fitted = undefined;
		this.svg.setAttribute('viewBox', points ? `0 0 ${this.w} ${this.h}` : '-50 -50 100 100');
		if (!points) this.stroke(6.8);
		this.draw(now());
	}

	/** A new mood, eased into. A run that ends snaps taut once on its way back to idle. */
	set(mood: Mood) {
		if (mood === this.to) return;
		const t = now();
		const k = (t - this.at) / EASE;
		this.from = k < 0.5 ? this.from : this.to;
		if (mood === 'idle' && this.to !== 'failed') this.snapAt = t;
		this.to = mood;
		this.at = t;
		loop.kick();
	}

	/** A one-time snap, as when a run finishes or a chat opens. */
	snap() {
		this.snapAt = now();
		loop.kick();
	}

	/** A new colour (one of the tokens' thread colours). */
	tint(color: string) {
		this.color = color;
		this.svg.dataset.color = color;
		this.path.style.stroke = `var(--thread-${color})`;
	}

	/** Hovering a thread plucks it: a standing wave that dies away ([thread.motion.pluck]). */
	pluck(strength = 1) {
		this.pluckAt = now();
		this.pluckAmp = strength;
		loop.kick();
	}

	/** Whether the thread needs frames just now. */
	get moving() {
		const t = now();
		return (this.to !== 'idle' && this.to !== 'failed') || t - this.snapAt < SNAP || t - this.at < EASE || t - this.pluckAt < PLUCK;
	}

	draw(clock: number) {
		const still = reduced?.matches ?? false;
		const t = still ? 1.7 : clock;
		if (this.svg.dataset.loop && !this.outline) {
			const speed = this.to === 'thinking' ? 2.9 : 7;
			const active = this.to !== 'idle' || clock - this.pluckAt < 1;
			const beat = still || !active ? 0 : Math.sin(speed * t);
			const shut = this.to === 'failed' || (!still && (clock - this.snapAt < 0.45 || (active && t % 5.1 < 0.13)));
			this.path.setAttribute('d', loopPath(this.svg.dataset.loop, beat, shut));
			return;
		}
		const { w, h } = this;
		const width = h > 12 ? stroke.large : stroke.small;
		const k = still ? 1 : ease((clock - this.at) / EASE);
		const sinceSnap = still ? 99 : clock - this.snapAt;
		const room = Math.max(h / 2 - width, 1);
		const steps = Math.max(48, Math.round(w / 0.75));
		const failed = (this.from === 'failed' ? 1 - k : 0) + (this.to === 'failed' ? k : 0);
		const end = 1 - 0.2 * failed;
		const sincePluck = still ? 99 : clock - this.pluckAt;
		const pluck =
			sincePluck < PLUCK ? room * 2 * motion.pluck.amplitude * this.pluckAmp * Math.exp(-motion.pluck.damping * sincePluck) * Math.sin(sincePluck * motion.pluck.frequency) : 0;
		if (this.outline) {
			this.drawShape(this.outline, t, k, sinceSnap, failed, pluck * (this.shapeRoom / room));
			return;
		}
		let d = '';
		for (let i = 0; i <= steps; i++) {
			const u = (end * i) / steps;
			const [ax, ay] = bend(this.from, u, w, room, t, sinceSnap);
			const [bx, by] = bend(this.to, u, w, room, t, sinceSnap);
			const dx = ax + (bx - ax) * k;
			const up = ay + (by - ay) * k + pluck * Math.sin(PI * u);
			d += `${i ? 'L' : 'M'}${at(u * w + dx)} ${at(h / 2 - up)}`;
		}
		this.path.setAttribute('d', d);
		this.stroke(width);
	}

	/** The stroke's width, set only when it changes: each set restyles the path. */
	private stroke(width: number) {
		const s = String(width);
		if (s === this.width) return;
		this.width = s;
		this.path.setAttribute('stroke-width', s);
	}

	/** How far its shape's moods bend it: more in a box taller than a row's (thread.rs, strand_in). */
	private get shapeRoom() {
		return SHAPE_ROOM * Math.max(this.h / STRAND_H, 1);
	}

	/** Its shape's stroke: thicker in a box taller than a row's. */
	private get shapeStroke() {
		return this.h > STRAND_H ? stroke.large : stroke.small;
	}

	/** The shape fitted into the box, made again only when the box changes size. */
	private fit(pts: number[][]): Fitted {
		const { w, h } = this;
		if (this.fitted && this.fitted.w === w && this.fitted.h === h) return this.fitted;
		let [sx, sy] = [0.1, 0.1];
		for (const [x, y] of pts) [sx, sy] = [Math.max(sx, Math.abs(x)), Math.max(sy, Math.abs(y))];
		const pad = 2 * this.shapeStroke + this.shapeRoom;
		const scale = Math.min((w - pad) / (2 * sx), (h - pad) / (2 * sy));
		const base = pts.map(([x, y]) => [w / 2 + x * scale, h / 2 + y * scale]);
		const along = [0];
		for (let i = 1; i < base.length; i++) along.push(along[i - 1] + Math.hypot(base[i][0] - base[i - 1][0], base[i][1] - base[i - 1][1]));
		const tangent = base.map((_, i) => {
			const [a, b] = [base[Math.max(i - 1, 0)], base[Math.min(i + 1, base.length - 1)]];
			const dist = Math.max(Math.hypot(b[0] - a[0], b[1] - a[1]), 1e-6);
			return [(b[0] - a[0]) / dist, (b[1] - a[1]) / dist];
		});
		this.fitted = { w, h, base, along, length: Math.max(along[along.length - 1], 1), tangent };
		return this.fitted;
	}

	/**
	 * The thread in its shape (thread.rs, strand): fitted into the box by its own width and height,
	 * each mood pushing it along its line and across it, as a straight thread is pushed along and up.
	 */
	private drawShape(pts: number[][], t: number, k: number, sinceSnap: number, failed: number, pluck: number) {
		const { base, along, length, tangent } = this.fit(pts);
		const room = this.shapeRoom;
		const push = (mood: Mood, u: number): [number, number] => (mood === 'failed' ? [0, 0] : bend(mood, u, length, room, t, sinceSnap));
		let d = '';
		for (let i = 0; i < base.length; i++) {
			const u = along[i] / length;
			const [tx, ty] = tangent[i];
			const [fa, fu] = push(this.from, u);
			const [ta, tu] = push(this.to, u);
			const al = fa + (ta - fa) * k;
			const up = fu + (tu - fu) * k + pluck * Math.sin(PI * u);
			const x = base[i][0] + tx * al + ty * up;
			const y = base[i][1] + ty * al - tx * up + failed * u * u * room * 1.6;
			d += `${i ? 'L' : 'M'}${at(x)} ${at(y)}`;
		}
		this.path.setAttribute('d', d);
		this.stroke(this.shapeStroke);
	}
}

/** What the loop draws: a thread, or a tie. */
interface Drawn {
	readonly svg: SVGSVGElement;
	visible: boolean;
	stale: boolean;
	readonly moving: boolean;
	draw(clock: number): void;
}

/** The one animation loop. */
const loop = (() => {
	const threads = new Set<Drawn>();
	let raf = 0;
	const seen =
		typeof IntersectionObserver === 'function'
			? new IntersectionObserver((entries) => {
					for (const e of entries)
						for (const th of threads)
							if (th.svg === e.target) {
								th.visible = e.isIntersecting;
								// Back in view, it's drawn as it is now.
								th.stale = true;
							}
					kick();
				})
			: undefined;
	function frame() {
		raf = 0;
		const c = now();
		let more = false;
		for (const th of threads) {
			if (!th.svg.isConnected) {
				threads.delete(th);
				seen?.unobserve(th.svg);
				continue;
			}
			if (!th.visible) continue;
			// Only the threads that move are drawn, and each once more as it comes to rest:
			// a still one drawn again looks the same.
			const moving = th.moving;
			if (moving || th.stale) th.draw(c);
			th.stale = moving;
			if (moving) more = true;
		}
		if (more && !reduced?.matches && !document.hidden) raf = requestAnimationFrame(frame);
	}
	function kick() {
		if (!raf) raf = requestAnimationFrame(frame);
	}
	reduced?.addEventListener('change', () => {
		// Still or moving, each is drawn again in its new way.
		for (const th of threads) th.stale = true;
		kick();
	});
	document.addEventListener('visibilitychange', kick);
	return {
		add(th: Drawn) {
			threads.add(th);
			seen?.observe(th.svg);
			th.draw(now());
			kick();
		},
		kick,
	};
})();

/**
 * Starts a thread in every `<svg data-thread>` under root: its colour from data-color, its mood
 * from data-mood, its shape from data-shape, and its size from its width and height attributes.
 */
export function threadsIn(root: ParentNode = document) {
	const made: Thread[] = [];
	for (const svg of root.querySelectorAll<SVGSVGElement>('svg[data-thread]')) {
		if (threads.has(svg)) continue;
		const th = new Thread(svg, {
			w: Number(svg.getAttribute('width')) || 26,
			h: Number(svg.getAttribute('height')) || 10,
			color: svg.dataset.color ?? 'grey',
			mood: (svg.dataset.mood as Mood) ?? 'idle',
			shape: svg.dataset.shape as Shape | undefined,
		});
		threads.set(svg, th);
		// Hovering what the thread belongs to (its row, its button) plucks it.
		svg.parentElement?.addEventListener('pointerenter', () => th.pluck(0.8));
		made.push(th);
	}
	return made;
}

const threads = new WeakMap<SVGSVGElement, Thread>();

/** The thread drawn in svg, once threadsIn has started it. */
export const threadOf = (svg: Element | null) => (svg ? threads.get(svg as SVGSVGElement) : undefined);

// ---------------------------------------------------------------------------------------------
// The thread between loom's knot and an integration's logo on Spools' wide cards (thread.rs, tie
// and span_drawn): slack, hanging and drifting, grey and dashed, until the integration is
// connected; then pulled straight and whole in ink, its dashes closing as it tightens, with one
// twang.

/** How long a tie twangs once it's pulled straight, in seconds (thread.rs, TWANG). */
const TWANG = 1.2;
/** A slack tie's dash (thread.rs, DASH). */
const DASH = 4;

export class Tie {
	readonly svg: SVGSVGElement;
	w = 0;
	readonly h: number;
	taut: boolean;
	private at = -99;
	private path: SVGPathElement;
	visible = true;
	stale = true;

	constructor(svg: SVGSVGElement, o: { h: number; taut: boolean }) {
		this.svg = svg;
		this.h = o.h;
		this.taut = o.taut;
		svg.setAttribute('fill', 'none');
		this.path = document.createElementNS(NS, 'path');
		this.path.setAttribute('stroke-width', String(stroke.small));
		this.path.style.transition = 'stroke 0.3s';
		this.ink();
		svg.append(this.path);
		// It runs across what room its card gives it, so it's measured whenever that changes.
		const measure = () => {
			this.w = svg.clientWidth;
			svg.setAttribute('viewBox', `0 0 ${this.w} ${this.h}`);
			this.stale = true;
			loop.kick();
		};
		if (typeof ResizeObserver === 'function') new ResizeObserver(measure).observe(svg);
		measure();
		loop.add(this);
	}

	/** Pulls it straight (or lets it go), eased, with one twang once it's straight. */
	pull(taut = true) {
		if (taut === this.taut) return;
		this.taut = taut;
		this.at = now();
		this.ink();
		loop.kick();
	}

	/** Grey while it's slack and ink once it's taut, as the rest of the app is black and white (spools.rs, spool_card). */
	private ink() {
		this.path.style.stroke = this.taut ? 'var(--ink)' : 'var(--ink-3)';
	}

	/** Slack, it drifts; pulled straight or let go, it moves until it settles. */
	get moving() {
		return !this.taut || now() - this.at < Math.max(TWANG, EASE);
	}

	draw(clock: number) {
		const still = reduced?.matches ?? false;
		const t = still ? 1.7 : clock;
		const since = still ? 99 : clock - this.at;
		const k = ease(since / EASE);
		const tight = this.taut ? k : 1 - k;
		const slack = 1 - tight;
		const { w, h } = this;
		const room = Math.max(h / 2 - stroke.small, 1);
		const steps = Math.max(32, Math.round(w / 1.5));
		let d = '';
		for (let i = 0; i <= steps; i++) {
			const u = i / steps;
			const arch = Math.sin(PI * u);
			// Slack, it hangs in the middle and drifts, as a thread held loosely at both ends.
			const sag = -arch * room * 0.75 * slack;
			const drift = Math.sin(TAU * (u * 1.2 - t * 0.22)) * arch * room * 0.3 * slack;
			const twang =
				this.taut && since < TWANG ? motion.snap.amplitude * room * Math.exp(-motion.snap.damping * since) * Math.sin(TAU * (motion.snap.frequency / 10) * since) * arch : 0;
			d += `${i ? 'L' : 'M'}${at(u * w)} ${at(h / 2 - (sag + drift + twang))}`;
		}
		this.path.setAttribute('d', d);
		// Its dashes close up as it's pulled straight.
		const gap = DASH * slack;
		this.path.setAttribute('stroke-dasharray', gap > 0.25 ? `${DASH} ${at(gap)}` : 'none');
	}
}

const ties = new WeakMap<SVGSVGElement, Tie>();

/** Starts a tie in every `<svg data-tie>` under root: its height from its height attribute, and taut when data-taut is there. */
export function tiesIn(root: ParentNode = document) {
	for (const svg of root.querySelectorAll<SVGSVGElement>('svg[data-tie]')) {
		if (ties.has(svg)) continue;
		ties.set(svg, new Tie(svg, { h: Number(svg.getAttribute('height')) || 28, taut: svg.hasAttribute('data-taut') }));
	}
}

/** The tie drawn in svg, once tiesIn has started it. */
export const tieOf = (svg: Element | null) => (svg ? ties.get(svg as SVGSVGElement) : undefined);

// ---------------------------------------------------------------------------------------------
// A server's ball of yarn (thread.rs, yarn), at rest as a connected one is: a soft ball in a pale
// tint with four strands of the tint wound round it, each tilted its own way by a number from the
// server's name.

const MASK = (1n << 64n) - 1n;
const YARN_COLORS = ['periwinkle', 'apricot', 'mint', 'pink', 'sky', 'gold', 'lavender'];

/** FNV-1a of the name, as thread.rs's seed_of. */
function seedOf(name: string) {
	let h = 0xcbf29ce484222325n;
	for (const b of new TextEncoder().encode(name)) h = ((h ^ BigInt(b)) * 0x100000001b3n) & MASK;
	return h;
}

/** Draws the yarn of the server named name in every `<svg data-yarn="name">` under root. */
export function yarnsIn(root: ParentNode = document) {
	for (const svg of root.querySelectorAll<SVGSVGElement>('svg[data-yarn]')) {
		if (svg.dataset.ready) continue;
		svg.dataset.ready = '1';
		const name = svg.dataset.yarn ?? '';
		const seed = name === 'This computer' ? 0n : seedOf(name);
		const color = seed === 0n ? 'apricot' : YARN_COLORS[Number(seed % 7n)];
		svg.setAttribute('viewBox', '0 0 32 32');
		svg.style.color = `var(--thread-${color})`;
		svg.setAttribute('stroke', 'currentColor');
		svg.setAttribute('stroke-width', '2.35');
		svg.setAttribute('stroke-linecap', 'round');
		svg.setAttribute('fill', 'none');
		const ball = document.createElementNS(NS, 'path');
		ball.setAttribute('transform', `rotate(${seed % 180n} 14 14)`);
		ball.setAttribute('d','M4 10C9-2 26 2 25 15C24 28 5 29 3 16Q2.5 13 4 10Z');
		const wound = ball.cloneNode() as SVGPathElement;
		ball.setAttribute('fill','currentColor');
		ball.setAttribute('fill-opacity','.11');
		wound.setAttribute('d','M4 17Q12 8 21 6M7 22Q14 13 25 11M12 24Q17 18 24 17M6 8Q10 8 13 10M16 15Q20 17 21 22');
		const end = document.createElementNS(NS, 'path');
		end.setAttribute('d','M12 25C20 25 18 19 24 25Q27 29 30 26');
		svg.append(ball, wound, end);
	}
}
