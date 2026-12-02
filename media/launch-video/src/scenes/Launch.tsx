// The whole video: one flight along a thread.
//
// The world is loom's knot drawn very large (32 × G pixels across), and the agents' answers sit
// beside it as stations. The camera starts on Biscuit at the thread's left end, flies along it from
// answer to answer, each stop shorter than the last, and pulls back when the music stops: the
// thread it flew along is the logo.
//
// Everything is placed in beats (src/beat.ts): the cues are in CUE, each station's beat in
// STATIONS, and the camera's stops are made from them in stopsFor.

import React, { useId, useMemo } from 'react';
import { AbsoluteFill, Audio, interpolate, staticFile, useCurrentFrame } from 'remotion';
import { beatAt, beatSeconds, FPS, TRACK } from '../beat';
import { colors, Palette, ThreadColor } from '../tokens';
import { PersonBubble } from '../ui/Chat';
import { Wordmark } from '../ui/Knot';
import { between, knotPts, knotStrokes, lengthOf, line, Pts, resample, shapePts, toPath } from '../ui/morph';
import { ease, Mood, Shape, Thread } from '../ui/thread';
import { mono, ui } from '../ui/type';
import { Weave } from '../ui/Weave';
import { Aurora } from '../views/Aurora';
import { Commits, COMMIT_DAYS } from '../views/Commits';
import { DRUM_H, DRUM_W, DrumMachine } from '../views/DrumMachine';
import { Checklist, CHECKLIST, Clock, CLOCK, Confetti, CONFETTI, Cube, CUBE, Life, LIFE, Orbit, ORBIT, PaletteView, PALETTE, Pixel, PIXEL, Weather, WEATHER, Wheel, WHEEL } from '../views/minis';
import { GAME, Noughts } from '../views/Noughts';

/**
 * When things happen, in the video's beats. The track's own moments (src/beat.ts): a snare brings
 * the drums in on 11, the groove starts on 12, the drums stop at 42.79 and one hit lands on 44.
 */
export const CUE = {
	draw: 0,
	tie: 2,
	star: 4,
	world: 5,
	ask: 5.2,
	weave: 6,
	play: 12,
	restyle: 16,
	save: 19,
	launch: 20,

	silence: 42.79,
	hit: 44,
	links: 46,
	fade: 49,
	end: 52,
};

const clamp = (x: number, a = 0, b = 1) => Math.min(b, Math.max(a, x));
const frac = (x: number) => x - Math.floor(x);
/** 0 before beat a, 1 after beat z, eased between. */
const span = (b: number, a: number, z: number) => ease((b - a) / (z - a));
/** 0 to 1 with an overshoot that settles, for things that pop in. */
const snap = (x: number) => (x <= 0 ? 0 : x >= 1 ? 1 : 1 - Math.cos(x * Math.PI * 1.5) * Math.exp(-x * 5));
/** Off slowly, across fast, on slowly: most of the way goes by in the middle third. */
const inOut = (x: number) => (x < 0.5 ? 8 * x ** 4 : 1 - (-2 * x + 2) ** 4 / 2);
/** A weave's progress, `rate` passes a beat: each snaps across, then waits for the next. */
const passes = (b: number, a: number, total: number, rate: number) => {
	const x = (b - a) * rate;
	if (x <= 0) return 0;
	const n = Math.floor(x);
	return clamp((n + (1 - (1 - Math.min(1, (x - n) * 1.6)) ** 3)) / total);
};
function mixHex(a: string, b: string, k: number) {
	const p = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
	const [x, y] = [p(a), p(b)];
	return `#${x.map((v, i) => Math.round(v + (y[i] - v) * clamp(k)).toString(16).padStart(2, '0')).join('')}`;
}

// ---------------------------------------------------------------------------------------------
// The thread: the knot's two strokes, G pixels to each unit of the logo's 32 grid.

const G = 300;
const [RISING, FALLING] = knotStrokes(16 * G, 16 * G, 32 * G, 8);
/** How far along the thread its second stroke starts, the one that falls over the first. */
const SPLIT = lengthOf(RISING) / (lengthOf(RISING) + lengthOf(FALLING));
const N = 1500;
const PATH = resample([...RISING, ...FALLING.slice(1)], N);
/** Where the logo cuts the rising stroke, so the falling one passes over it (design/logo/knot.svg). */
const GAP = `M${13.67 * G} ${22.24 * G} C ${14.8 * G} ${23.3 * G}, ${16.3 * G} ${24.1 * G}, ${18.14 * G} ${24.34 * G}`;

/** The thread's point at s (0 to 1 along it), and which way it runs there. */
function pathAt(s: number): { p: [number, number]; dir: [number, number] } {
	const f = clamp(s) * (N - 1);
	const i = Math.min(N - 2, Math.floor(f));
	const [a, z] = [PATH[i], PATH[i + 1]];
	const d = Math.hypot(z[0] - a[0], z[1] - a[1]) || 1;
	return { p: [a[0] + (z[0] - a[0]) * (f - i), a[1] + (z[1] - a[1]) * (f - i)], dir: [(z[0] - a[0]) / d, (z[1] - a[1]) / d] };
}

// ---------------------------------------------------------------------------------------------
// The agents, as on loom.rip's live app, and their answers along the thread.

const AGENTS = {
	biscuit: { name: 'Biscuit', color: 'apricot' as ThreadColor, shape: 'star' as Shape | undefined },
	otto: { name: 'Otto', color: 'coral' as ThreadColor, shape: 'snail' as Shape | undefined },
	moss: { name: 'Moss', color: 'mint' as ThreadColor, shape: 'heart' as Shape | undefined },
	pip: { name: 'Pip', color: 'lavender' as ThreadColor, shape: undefined as Shape | undefined },
	juniper: { name: 'Juniper', color: 'sky' as ThreadColor, shape: 'yarn' as Shape | undefined },
};

interface Station {
	id: string;
	agent: keyof typeof AGENTS;
	/** The beat the camera lands on it and its agent starts weaving. */
	at: number;
	/** Beats the camera takes to fly to it. */
	hop: number;
	/** Where it is along the thread, and on which side: 1 is to the left of the way the thread runs. */
	s: number;
	side: 1 | -1;
	w: number;
	h: number;
	ask: string;
	/** Beats its weaving takes, and how long before the camera lands it starts: the quick ones are woven as it arrives. */
	weave: number;
	early?: number;
	/** No ask or agent's row over it: the phone, which has them inside. */
	bare?: boolean;
}

const STATIONS: Station[] = [
	{ id: 'drum', agent: 'biscuit', at: CUE.weave, hop: 0, s: 0.035, side: 1, w: DRUM_W * 1.3, h: DRUM_H * 1.3, ask: 'make me a drum machine', weave: 6 },
	{ id: 'aurora', agent: 'otto', at: 21, hop: 1, s: 0.115, side: -1, w: 704, h: 352, ask: 'draw the northern lights over a fjord', weave: 1.5 },
	{ id: 'noughts', agent: 'moss', at: 24, hop: 0.8, s: 0.27, side: -1, w: 360, h: 438, ask: 'play noughts and crosses with juniper', weave: 0.25, early: 0.35 },
	{ id: 'commits', agent: 'pip', at: 28, hop: 0.45, s: 0.345, side: 1, w: 560, h: 330, ask: 'hows loom going', weave: 0.25 },
	{ id: 'phone', agent: 'juniper', at: 30, hop: 0.6, s: 0.42, side: -1, w: 344, h: 704, ask: '', weave: 0, bare: true },
	{ id: 'weather', agent: 'otto', at: 32, hop: 0.6, s: 0.48, side: 1, ...WEATHER, ask: 'do i need a jacket in voss', weave: 0.5 },
	{ id: 'confetti', agent: 'biscuit', at: 34, hop: 0.6, s: 0.535, side: -1, ...CONFETTI, ask: 'a button that makes confetti', weave: 0.5 },
	{ id: 'palette', agent: 'pip', at: 36, hop: 0.5, s: 0.59, side: 1, ...PALETTE, ask: 'colours for my room', weave: 0.25, early: 0.2 },
	{ id: 'wheel', agent: 'moss', at: 37, hop: 0.45, s: 0.635, side: -1, ...WHEEL, ask: 'whats for dinner', weave: 0.25, early: 0.2 },
	{ id: 'checklist', agent: 'juniper', at: 38, hop: 0.45, s: 0.675, side: 1, ...CHECKLIST, ask: 'packing list for the cabin', weave: 0.25, early: 0.2 },
	{ id: 'orbit', agent: 'otto', at: 39, hop: 0.45, s: 0.715, side: -1, ...ORBIT, ask: 'a tiny solar system', weave: 0.25, early: 0.2 },
	// The last four get a quarter of a second each, one on each half beat.
	{ id: 'cube', agent: 'moss', at: 40, hop: 0.25, s: 0.763, side: -1, ...CUBE, ask: 'spin a cube', weave: 0.2, early: 0.2 },
	{ id: 'clock', agent: 'pip', at: 40.5, hop: 0.25, s: 0.817, side: 1, ...CLOCK, ask: 'what time is it', weave: 0.2, early: 0.2 },
	{ id: 'life', agent: 'biscuit', at: 41, hop: 0.25, s: 0.871, side: -1, ...LIFE, ask: 'game of life', weave: 0.2, early: 0.2 },
	{ id: 'pixel', agent: 'juniper', at: 41.5, hop: 0.25, s: 0.925, side: 1, ...PIXEL, ask: 'pixel art', weave: 0.2, early: 0.2 },
];

/** A station in the world: its view's top left corner, and the block of it with what's over it. */
interface Placed extends Station {
	x: number;
	y: number;
	/** How big its agent's thread is drawn, and how much room the ask and the agent's row take over it. */
	icon: number;
	head: number;
	cx: number;
	cy: number;
	bw: number;
	bh: number;
	/** The thread's point it hangs from. */
	p: [number, number];
}

const PLACED: Placed[] = STATIONS.map((st) => {
	const icon = st.id === 'drum' ? 56 : 40;
	const head = st.bare ? 0 : icon + 92;
	const { p, dir } = pathAt(st.s);
	const n = [dir[1] * st.side, -dir[0] * st.side];
	const [bw, bh] = [st.w, st.h + head];
	const reach = (Math.abs(n[0]) * bw + Math.abs(n[1]) * bh) / 2 + 120;
	const [cx, cy] = [p[0] + n[0] * reach, p[1] + n[1] * reach];
	return { ...st, icon, head, p, cx, cy, bw, bh, x: cx - bw / 2, y: cy - bh / 2 + head };
});
const DRUM = PLACED[0];
const PHONE = PLACED.find((st) => st.id === 'phone')!;
/** The middle of a station's agent's thread, in the world. */
const iconOf = (st: Placed): [number, number] => [st.x + st.icon / 2, st.y - 10 - st.icon / 2];

/** The moves of Moss's game with Juniper land on these beats, the first as the camera does, each drawn over the third of a beat before. */
const MOVES = [24, 24.5, 25, 25.5, 26, 26.5, 27];
const WON = MOVES[MOVES.length - 1];
function movesAt(b: number) {
	let n = 0;
	for (const at of MOVES) n += clamp((b - (at - 0.3)) / 0.3);
	return n + clamp((b - WON) / 0.15);
}

/** When the drum machine, folded into its component, leaves for the thread. */
const PILL_OFF = 19.85;

/** What the person asks of the drum machine, and when. */
const DRUM_ASKS = [
	{ at: CUE.ask, text: 'make me a drum machine' },
	{ at: 16, text: 'make it light' },
	{ at: 17, text: 'round pads' },
	{ at: 18, text: 'all pink' },
	{ at: CUE.save, text: 'save it' },
];

// ---------------------------------------------------------------------------------------------
// The camera: where it looks (the world's point at the frame's middle), how close, and its tilt.

interface Cam {
	x: number;
	y: number;
	z: number;
	r: number;
}
interface Stop extends Cam {
	at: number;
	/** Beats of flying before it lands on `at`. */
	hop: number;
	/** How much it pushes in while it stays, as a part of its zoom. */
	push?: number;
	/** How far it pulls back mid-flight, as a part of its zoom, and how much it banks, in degrees. */
	dip?: number;
	bank?: number;
	/** The small punch in as it lands. */
	kick?: number;
	/** How it flies there: off and on gently (as it does unless told), fast off, or faster and faster into a dead stop. */
	how?: 'inOut' | 'out' | 'in';
}

/**
 * Where the logo ends up on the frame: the knot beside the wordmark as loom.rip sets them
 * (site/src/pages/index.astro), the knot's box 1.3 em with 0.3 em between, 3.72 em across in all.
 * `em` is the wordmark's size, and x and y the middle of the knot's box.
 */
function endCard(W: number, H: number) {
	const em = (W * (H > W ? 0.84 : 0.62)) / 3.72;
	return { em, size: em * 1.3, x: W / 2 - em * 1.25, y: H / 2 - em * 0.2 };
}

function stopsFor(W: number, H: number): Stop[] {
	const fit = (bw: number, bh: number, most = 2.1) => Math.min(most, (W * 0.84) / bw, (H * 0.86) / bh);
	const d = DRUM;
	const zd = fit(d.bw + 110, d.bh + 70);
	const mid = d.y + d.h / 2;
	const [ix, iy] = iconOf(d);
	// As near as the drum machine goes with all of it still on the frame.
	const near = Math.min(zd * 1.24, (W * 0.9) / d.w);
	const stops: Stop[] = [
		// On Biscuit, where the knot comes loose into its star.
		{ at: 0, hop: 0, x: ix, y: iy, z: 2.6, r: 0, push: 0.08 },
		// The ask, then back for the weave.
		{ at: 5.5, hop: 0.9, x: d.cx, y: d.y - d.head / 2, z: fit(d.bw + 70, d.head + 150, 2.3), r: 0, push: 0.03 },
		{ at: 7, hop: 1.1, x: d.cx, y: d.cy, z: zd * 0.9, r: 0, push: 0.16 },
		// The drums come in: onto the pads, round a little two beats on, and a punch for each restyle.
		{ at: CUE.play, hop: 0.3, x: d.cx, y: mid, z: near, r: 0, push: 0.04, kick: 0.09 },
		{ at: 14, hop: 0.3, x: d.cx, y: mid - 24, z: near * 0.84, r: 2.2, push: 0.1, kick: 0.07 },
		{ at: 16, hop: 0.25, x: d.cx, y: mid - 40, z: near * 0.86, r: -1.6, kick: 0.08 },
		{ at: 17, hop: 0.25, x: d.cx, y: mid, z: near * 0.97, r: 1.6, kick: 0.08 },
		{ at: 18, hop: 0.25, x: d.cx, y: mid - 10, z: near * 0.9, r: -1.1, kick: 0.08 },
		{ at: CUE.save, hop: 0.25, x: d.cx, y: d.cy, z: zd * 0.95, r: 0, kick: 0.05 },
	];
	PLACED.forEach((st, i) => {
		if (i === 0) return;
		// The phone is tall: the camera goes for its top half, where the component lands.
		const [y, z] = st.bare ? [st.y + 240, fit(st.bw + 150, 470, 2.2)] : [st.cy, fit(st.bw + 150, st.bh + 70)];
		stops.push({ at: st.at, hop: st.hop, x: st.cx, y, z, r: i % 2 ? 1.2 : -1.2, push: 0.06, dip: st.hop > 0.7 ? 0.38 : st.hop > 0.35 ? 0.26 : 0.14, bank: 4.5, kick: 0.06 });
		// The game: nearer on every bar of it, and onto the board for the win.
		if (st.id === 'noughts') {
			const board = st.cy + st.head / 2;
			const most = Math.min(z * 1.42, (H * 0.84) / st.h, (W * 0.94) / (st.w + 170));
			[25, 26, WON].forEach((at, n) => stops.push({ at, hop: 0.2, x: st.cx, y: st.cy + ((board - st.cy) * (n + 1)) / 3, z: z + ((most - z) * (n + 1)) / 3, r: n === 2 ? 0 : n % 2 ? -1.4 : 1.4, push: 0.04, kick: n === 2 ? 0.1 : 0.06 }));
		}
	});
	// The music stops: all of it at once. Then it falls away into the hit, and the thread is the logo.
	const end = endCard(W, H);
	const ze = end.size / (32 * G);
	stops.push({ at: 43.3, hop: 1.2, x: 16 * G, y: 15.4 * G, z: Math.min((W * 0.86) / (29 * G), (H * 0.8) / (21.5 * G)), r: 0, push: -0.03, kick: 0, how: 'out' });
	stops.push({ at: CUE.hit, hop: 0.45, x: 16 * G - (end.x - W / 2) / ze, y: 16 * G - (end.y - H / 2) / ze, z: ze, r: 0, push: 0, kick: 0, how: 'in' });
	return stops.sort((a, z) => a.at - z.at);
}

function cameraAt(stops: Stop[], b: number): Cam {
	let i = 0;
	while (i + 1 < stops.length && stops[i + 1].at <= b) i++;
	const cur = stops[i];
	const next = stops[i + 1];
	const leave = next ? next.at - next.hop : cur.at + 8;
	const stay = clamp((Math.min(b, leave) - cur.at) / Math.max(leave - cur.at, 0.001));
	let cam: Cam = { x: cur.x, y: cur.y, z: cur.z * (1 + (cur.push ?? 0.04) * stay), r: cur.r };
	if (next && b > leave) {
		const v = (b - leave) / next.hop;
		const k = next.how === 'in' ? v ** 3 : next.how === 'out' ? 1 - (1 - v) ** 4 : inOut(v);
		const arc = Math.sin(Math.PI * v);
		cam = {
			x: cam.x + (next.x - cam.x) * k,
			y: cam.y + (next.y - cam.y) * k,
			z: (cam.z + (next.z - cam.z) * k) * (1 - (next.dip ?? 0) * arc),
			r: cam.r + (next.r - cam.r) * k + (next.bank ?? 0) * arc * Math.sign(next.x - cam.x),
		};
	} else cam.z *= 1 + (cur.kick ?? 0) * Math.exp(-(b - cur.at) * 7);
	// A small bounce on every beat while the drums play.
	if (b >= CUE.play && b < CUE.silence) cam.z *= 1 + 0.012 * Math.exp(-frac(b) * 7);
	return cam;
}

/** Where a point of the world is on the frame. */
function toFrame(cam: Cam, x: number, y: number, W: number, H: number): [number, number] {
	const a = (cam.r * Math.PI) / 180;
	const [dx, dy] = [(x - cam.x) * cam.z, (y - cam.y) * cam.z];
	return [W / 2 + dx * Math.cos(a) - dy * Math.sin(a), H / 2 + dx * Math.sin(a) + dy * Math.cos(a)];
}
/** Whether a point of the world is on the frame, or within pad of it. */
function inView(cam: Cam, x: number, y: number, W: number, H: number, pad: number) {
	const reach = Math.hypot(W, H) / 2 / cam.z + pad;
	return Math.abs(x - cam.x) < reach && Math.abs(y - cam.y) < reach;
}
const groupOf = (cam: Cam, W: number, H: number) => `translate(${W / 2} ${H / 2}) rotate(${cam.r}) scale(${cam.z}) translate(${-cam.x} ${-cam.y})`;

// ---------------------------------------------------------------------------------------------
// The ground the camera flies over: a faint weave, and specks further down that pass more slowly.

const hash = (i: number, j: number) => frac(Math.sin(i * 127.1 + j * 311.7) * 43758.5453);

const Ground: React.FC<{ cam: Cam; W: number; H: number; b: number; c: Palette }> = ({ cam, W, H, b, c }) => {
	const reach = Math.hypot(W, H) / 2 / cam.z;
	const cell = 180;
	const lines: string[] = [];
	const fine = clamp((cam.z - 0.24) / 0.3);
	if (fine > 0) {
		for (let x = Math.floor((cam.x - reach) / cell) * cell; x <= cam.x + reach; x += cell) lines.push(`M${x} ${cam.y - reach} V${cam.y + reach}`);
		for (let y = Math.floor((cam.y - reach) / cell) * cell; y <= cam.y + reach; y += cell) lines.push(`M${cam.x - reach} ${y} H${cam.x + reach}`);
	}
	// The specks are half as far along as the camera, and half as much nearer.
	const deep = { x: cam.x * 0.5, y: cam.y * 0.5, z: 0.45 + cam.z * 0.3 };
	const far = Math.hypot(W, H) / 2 / deep.z;
	const specks: React.ReactNode[] = [];
	const gone = 1 - span(b, 43.4, CUE.hit);
	if (gone > 0)
		for (let i = Math.floor((deep.x - far) / 240); i <= (deep.x + far) / 240; i++)
			for (let j = Math.floor((deep.y - far) / 240); j <= (deep.y + far) / 240; j++)
				specks.push(<circle key={`${i} ${j}`} cx={(i + hash(i, j)) * 240} cy={(j + hash(j, i + 7)) * 240} r={(1.2 + 2 * hash(i + 3, j)) / deep.z} fill={c.ink} opacity={0.07 + 0.16 * hash(i, j + 5)} />);
	return (
		<svg width={W} height={H} style={{ position: 'absolute', inset: 0, overflow: 'visible' }}>
			<g transform={`translate(${W / 2} ${H / 2}) rotate(${cam.r}) scale(${deep.z}) translate(${-deep.x} ${-deep.y})`} opacity={gone}>
				{specks}
			</g>
			<g transform={groupOf(cam, W, H)}>
				<path d={lines.join(' ')} stroke={c.ink} strokeOpacity={0.055 * fine} strokeWidth={1.4 / cam.z} fill="none" />
			</g>
		</svg>
	);
};

// ---------------------------------------------------------------------------------------------
// The thread itself, in its agents' colours until the hit, then the logo in ink.

/** The thread's parts between its stations, each running from one agent's colour to the next. */
const PARTS = (() => {
	const cuts = [...new Set([0, ...PLACED.map((st) => st.s), SPLIT, 1])].sort((a, z) => a - z);
	return cuts.slice(1).map((z, i) => {
		const a = cuts[i];
		const pts = PATH.slice(Math.floor(a * (N - 1)), Math.ceil(z * (N - 1)) + 1);
		return { a, z, d: toPath(pts), from: pts[0], to: pts[pts.length - 1], rising: z <= SPLIT + 1e-6 };
	});
})();

/** The thread's colour at s: its stations' agents' colours, running into each other between them. */
function colourAt(c: Palette, s: number) {
	const of = (st: Placed) => c.thread[AGENTS[st.agent].color];
	if (s <= PLACED[0].s) return of(PLACED[0]);
	for (let i = 1; i < PLACED.length; i++) if (s <= PLACED[i].s) return mixHex(of(PLACED[i - 1]), of(PLACED[i]), (s - PLACED[i - 1].s) / (PLACED[i].s - PLACED[i - 1].s));
	return of(PLACED[PLACED.length - 1]);
}

const MainThread: React.FC<{ cam: Cam; W: number; H: number; b: number; c: Palette }> = ({ cam, W, H, b, c }) => {
	const id = useId().replace(/:/g, '');
	const end = endCard(W, H);
	const ink = clamp((b - CUE.hit) / 0.2);
	// Nine pixels on the frame however far the camera is, and the logo's weight once it's the logo: 2.2 on its 32 grid, as design/logo/README.md has it at this size.
	const grown = snap((b - CUE.hit) / 0.6);
	const weight = (9 + ((2.2 / 32) * end.size - 9) * grown) / cam.z;
	const gap = clamp((b - CUE.hit - 0.1) / 0.4);
	const draw = (rising: boolean) =>
		PARTS.filter((part) => part.rising === rising).map((part) => (
			<path key={part.a} d={part.d} stroke={ink >= 1 ? c.ink : `url(#${id}${Math.round(part.a * 1e4)})`} strokeWidth={weight} fill="none" strokeLinecap="round" strokeLinejoin="round" />
		));
	// The music goes on, and so does the logo: on every beat a colour runs along it, each agent's in turn.
	const since = b - CUE.hit;
	const lap = since >= 1 && since < CUE.end - CUE.hit - 1 ? frac(since) : -1;
	const head = 1.24 * ease(lap / 0.9);
	const run = (rising: boolean) => {
		if (lap < 0) return null;
		const [a, z] = [Math.max(rising ? 0 : SPLIT, head - 0.24), Math.min(rising ? SPLIT : 1, head)];
		if (z - a < 0.004) return null;
		const agent = Object.values(AGENTS)[Math.floor(since) % Object.keys(AGENTS).length];
		return <path d={toPath(PATH.slice(Math.floor(a * (N - 1)), Math.ceil(z * (N - 1)) + 1))} stroke={c.thread[agent.color]} strokeWidth={weight} fill="none" strokeLinecap="round" strokeLinejoin="round" />;
	};
	return (
		<svg width={W} height={H} style={{ position: 'absolute', inset: 0, overflow: 'visible' }}>
			<defs>
				{PARTS.map((part) => (
					<linearGradient key={part.a} id={`${id}${Math.round(part.a * 1e4)}`} gradientUnits="userSpaceOnUse" x1={part.from[0]} y1={part.from[1]} x2={part.to[0]} y2={part.to[1]}>
						<stop offset="0" stopColor={mixHex(colourAt(c, part.a), c.ink, ink)} />
						<stop offset="1" stopColor={mixHex(colourAt(c, part.z), c.ink, ink)} />
					</linearGradient>
				))}
				<mask id={`${id}gap`} maskUnits="userSpaceOnUse" x={-4000} y={-4000} width={40 * G} height={40 * G}>
					<rect x={-4000} y={-4000} width={40 * G} height={40 * G} fill="white" />
					{gap > 0 ? <path d={GAP} stroke="black" strokeWidth={weight * 2.15 * gap} fill="none" strokeLinecap="round" /> : null}
				</mask>
			</defs>
			<g transform={groupOf(cam, W, H)}>
				<g mask={gap > 0 ? `url(#${id}gap)` : undefined}>
					{draw(true)}
					{run(true)}
				</g>
				{draw(false)}
				{run(false)}
				{/* Each agent's own thread, tied onto it. */}
				{PLACED.map((st) => {
					if (st.bare || !inView(cam, st.cx, st.cy, W, H, 900)) return null;
					const drawn = st === DRUM ? span(b, CUE.world, CUE.world + 0.5) : span(b, st.at - 0.6, st.at - 0.15);
					const [ix, iy] = iconOf(st);
					if (drawn <= 0 || b > 43.9) return null;
					return <path key={st.id} d={`M${st.p[0]} ${st.p[1]} Q ${ix - 84} ${st.p[1]}, ${ix - 84} ${(st.p[1] + iy) / 2} T ${ix - 4} ${iy}`} stroke={c.thread[AGENTS[st.agent].color]} strokeWidth={Math.max(3.4, 3 / cam.z)} strokeOpacity={0.7} fill="none" strokeLinecap="round" pathLength={1} strokeDasharray="1 1" strokeDashoffset={1 - drawn} />;
				})}
			</g>
		</svg>
	);
};

// ---------------------------------------------------------------------------------------------
// The drum machine, and it folded into a component.

const Drum: React.FC<{ b: number; u: number; done?: boolean }> = ({ b, u, done = false }) => {
	const at = done ? 99 : b;
	const c = at >= 16 ? colors.light : colors.dark;
	const step = b >= CUE.play ? ((b - CUE.play) * 4) % 16 : -1;
	return <DrumMachine u={u} c={c} bpm={Math.round(TRACK.bpm)} step={step} round={at >= 17 ? 2 : 1} dots={at >= 17} tint={at >= 18 ? 'pink' : undefined} />;
};

const PILL = { w: 300, h: 64 };
/** A component's mark: four small blocks. */
const Blocks: React.FC<{ size: number; color: string }> = ({ size, color }) => (
	<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke={color} strokeWidth={2.4} strokeLinejoin="round">
		<rect x="3" y="3" width="7.5" height="7.5" rx="1.6" />
		<rect x="13.5" y="3" width="7.5" height="7.5" rx="1.6" />
		<rect x="3" y="13.5" width="7.5" height="7.5" rx="1.6" />
		<rect x="13.5" y="13.5" width="7.5" height="7.5" rx="1.6" />
	</svg>
);
const PillLabel: React.FC = () => (
	<div style={{ width: '100%', height: '100%', display: 'flex', alignItems: 'center', justifyContent: 'center', gap: 12, fontFamily: ui, fontSize: 27, fontWeight: 600, color: colors.light.ink, whiteSpace: 'nowrap' }}>
		<Blocks size={28} color={colors.light.thread.pink} />
		drum machine
	</div>
);
const pillBox: React.CSSProperties = { background: colors.light.raised, border: `2px solid ${colors.light.lineStrong}`, boxSizing: 'border-box' };

/** A view folding into its component's pill (k from 0 to 1), or out of it. */
const Fold: React.FC<{ k: number; w: number; h: number; children: React.ReactNode }> = ({ k, w, h, children }) => {
	const [cw, ch] = [w + (PILL.w - w) * k, h + (PILL.h - h) * k];
	return (
		<div style={{ position: 'relative', width: w, height: h }}>
			<div style={{ ...pillBox, position: 'absolute', left: (w - cw) / 2, top: (h - ch) / 2, width: cw, height: ch, borderRadius: 18 + 14 * k, overflow: 'hidden' }}>
				<div style={{ position: 'absolute', left: (cw - w) / 2 - 2, top: (ch - h) / 2 - 2, width: w, height: h, opacity: 1 - clamp(k * 2.2) }}>{children}</div>
				<div style={{ position: 'absolute', inset: 0, opacity: clamp(k * 2.5 - 1.2) }}>
					<PillLabel />
				</div>
			</div>
		</div>
	);
};

/** Where the pill is once it's left the drum machine: along the thread to Juniper's phone, and in. */
function pillAt(b: number): { x: number; y: number; shown: number } | undefined {
	const from: [number, number] = [DRUM.x + DRUM.w / 2, DRUM.y + DRUM.h / 2];
	if (b < PILL_OFF || b > PHONE.at + 0.4) return undefined;
	const along = pathAt(DRUM.s + (PHONE.s - DRUM.s) * clamp((b - CUE.launch) / 1.6) ** 2.2).p;
	// It drops onto the thread as it sets off along it, the camera after it.
	const up = 1 - ease((b - PILL_OFF) / 0.45);
	if (b < PHONE.at) return { x: along[0] + (from[0] - DRUM.p[0]) * up, y: along[1] + (from[1] - DRUM.p[1]) * up, shown: 1 };
	const k = ease((b - PHONE.at) / 0.35);
	const to: [number, number] = [PHONE.x + PHONE.w / 2, PHONE.y + PHONE_DRUM_Y + 30];
	return { x: along[0] + (to[0] - along[0]) * k, y: along[1] + (to[1] - along[1]) * k, shown: 1 - clamp((b - PHONE.at - 0.3) / 0.1) };
}

// ---------------------------------------------------------------------------------------------
// Juniper's chat on an iPhone, where the component lands and plays.

const PHONE_DRUM_Y = 262;
const Phone: React.FC<{ b: number; t: number; c: Palette }> = ({ b, t, c }) => {
	const since = b - PHONE.at;
	const pop = snap((since + 0.7) / 0.5);
	if (pop <= 0) return null;
	const sky = c.thread.sky;
	const dw = 300;
	const dh = DRUM_H * (dw / DRUM_W);
	return (
		<div style={{ width: PHONE.w, height: PHONE.h, boxSizing: 'border-box', borderRadius: 54, background: c.bg, border: `3px solid ${c.lineStrong}`, boxShadow: '0 30px 90px rgba(0,0,0,0.55)', overflow: 'hidden', position: 'relative', transform: `scale(${0.75 + 0.25 * pop})`, opacity: clamp(pop * 3) }}>
			<div style={{ position: 'absolute', left: PHONE.w / 2 - 52, top: 14, width: 104, height: 30, borderRadius: 15, background: '#000' }} />
			<div style={{ position: 'absolute', left: 0, right: 0, top: 58, height: 56, display: 'flex', alignItems: 'center', justifyContent: 'center', gap: 9, borderBottom: `1px solid ${c.line}`, fontFamily: ui, fontSize: 20, fontWeight: 600, color: c.ink }}>
				<Thread w={24} h={22} color={sky} t={t} shape="yarn" stroke={2.2} />
				Juniper
			</div>
			<div style={{ position: 'absolute', right: 18, top: 140, transform: `scale(${snap((since + 0.3) / 0.4)})`, transformOrigin: '100% 100%' }}>
				<PersonBubble text="biscuits drum machine pls" agent={sky} c={c} u={1.15} style={{ whiteSpace: 'nowrap' }} />
			</div>
			<div style={{ position: 'absolute', left: 20, top: 214, display: 'flex', alignItems: 'center', gap: 8, fontFamily: ui, fontSize: 16, fontWeight: 500, color: c.ink2, opacity: span(since, 0.1, 0.3) }}>
				<Thread w={20} h={18} color={sky} t={t} shape="yarn" stroke={2} mood={since < 0.8 ? 'tool' : 'idle'} />
				Juniper
			</div>
			{since >= 0.3 ? (
				<div style={{ position: 'absolute', left: (PHONE.w - 6 - dw) / 2, top: PHONE_DRUM_Y - 20 }}>
					<Fold k={1 - snap((since - 0.35) / 0.5)} w={dw} h={dh}>
						<Drum b={b} u={dw / DRUM_W} done />
					</Fold>
				</div>
			) : null}
			<div style={{ position: 'absolute', left: 20, right: 20, bottom: 30, height: 50, borderRadius: 25, border: `1.5px solid ${c.lineStrong}`, background: c.raised }} />
		</div>
	);
};

// ---------------------------------------------------------------------------------------------
// A station: the ask, the agent's row, and its answer woven in by its thread.

function viewOf(st: Placed, b: number, t: number, c: Palette) {
	const mini = { c, t, since: b - st.at, color: c.thread[AGENTS[st.agent].color] };
	switch (st.id) {
		case 'aurora':
			return <Aurora u={1.1} c={c} t={t} />;
		case 'noughts':
			return <Noughts u={1} c={c} t={t} moves={clamp(movesAt(b), 0, GAME.length + 1)} struck={clamp((b - WON - 0.08) / 0.2)} />;
		case 'commits':
			return <Commits u={1} c={c} grown={clamp((b - st.at - 0.1) * 16, 0, COMMIT_DAYS)} color={mini.color} />;
		case 'weather':
			return <Weather {...mini} />;
		case 'confetti':
			return <Confetti {...mini} />;
		case 'palette':
			return <PaletteView {...mini} />;
		case 'wheel':
			return <Wheel {...mini} />;
		case 'checklist':
			return <Checklist {...mini} />;
		case 'orbit':
			return <Orbit {...mini} />;
		case 'cube':
			return <Cube {...mini} />;
		case 'clock':
			return <Clock {...mini} />;
		case 'life':
			return <Life {...mini} since={mini.since + 0.2} />;
		default:
			return <Pixel {...mini} />;
	}
}

const StationBlock: React.FC<{ st: Placed; b: number; t: number; c: Palette }> = ({ st, b, t, c }) => {
	const gone = span(b, 43.5, 43.95);
	const wrap: React.CSSProperties = { position: 'absolute', left: st.x, top: st.y, width: st.w, transform: `scale(${1 - gone})`, transformOrigin: `${st.w / 2}px ${st.h / 2}px`, opacity: 1 - gone };
	if (st.bare)
		return (
			<div style={wrap}>
				<Phone b={b} t={t} c={c} />
			</div>
		);
	const drum = st === DRUM;
	const agent = AGENTS[st.agent];
	const col = c.thread[agent.color];
	const rows = drum ? 19 : Math.max(5, Math.round(st.h / (st.weave < 0.4 ? 28 : 15)));
	const band = st.weave < 0.4 ? 3 : 5;
	const from = st.at - (st.early ?? 0);
	const progress = passes(b, from, rows + band, (rows + band) / st.weave);
	const mood: Mood = b < from ? 'thinking' : progress < 1 ? 'writing' : 'idle';
	const asks = drum ? DRUM_ASKS : [{ at: st.at - 0.45, text: st.ask }];
	const ask = [...asks].reverse().find((a) => b >= a.at);
	const here = drum ? (b >= CUE.world ? 1 : 0) : span(b, st.at - 0.55, st.at - 0.2);
	// Each agent's thread twangs on the beat while the drums play.
	const pluck = b >= CUE.play && b < CUE.silence ? st.icon * 0.2 * Math.exp(-frac(b) * 5) * Math.sin(frac(b) * 21) : 0;
	const fold = drum ? span(b, 19.12, 19.5) : 0;
	// A restyle lands with a small bounce, and so does the component once it's folded.
	const bounce = !drum ? 1 : b >= 19.5 ? 1 + 0.14 * Math.exp(-(b - 19.5) * 9) : b >= CUE.restyle && b < CUE.save ? 1 + 0.045 * Math.exp(-frac(b) * 8) : 1;
	return (
		<div style={wrap}>
			<div style={{ position: 'absolute', right: 0, top: -st.head, height: 70, display: 'flex', justifyContent: 'flex-end', alignItems: 'flex-end' }}>
				{ask ? (
					<div key={ask.text} style={{ transform: `scale(${0.5 + 0.5 * snap((b - ask.at) / 0.55)})`, transformOrigin: '100% 100%', opacity: clamp((b - ask.at) * 6), flexShrink: 0 }}>
						<PersonBubble text={ask.text} agent={col} c={c} u={1.6} style={{ whiteSpace: 'nowrap', maxWidth: 'none' }} />
					</div>
				) : null}
			</div>
			<div style={{ position: 'absolute', left: 0, top: -10 - st.icon, height: st.icon, display: 'flex', alignItems: 'center', gap: st.icon * 0.3, fontFamily: ui, fontSize: st.icon * 0.56, fontWeight: 500, color: c.ink2, opacity: here }}>
				<Thread w={st.icon} h={agent.shape ? st.icon : st.icon * 0.46} color={col} t={t} shape={agent.shape} stroke={st.icon / 13} mood={mood} pluck={pluck} />
				<span>{agent.name}</span>
			</div>
			{b >= from && !(drum && b >= PILL_OFF) ? (
				<div style={{ transform: `scale(${bounce})`, transformOrigin: '50% 50%' }}>
					{fold > 0 ? (
						<Fold k={fold} w={st.w} h={st.h}>
							<Drum b={b} u={1.3} />
						</Fold>
					) : (
						<Weave w={st.w} h={st.h} progress={progress} color={col} warp={c.ink3} pitch={st.h / rows} band={band} from={[2, -10 - st.icon / 2]} radius={16}>
							{drum ? <Drum b={b} u={1.3} /> : viewOf(st, b, t, c)}
						</Weave>
					)}
				</div>
			) : null}
		</div>
	);
};

// ---------------------------------------------------------------------------------------------
// The first bars: one thread draws in, ties loom's knot, and comes loose into Biscuit's star.

const Opening: React.FC<{ b: number; c: Palette; cam: Cam; W: number; H: number }> = ({ b, c, cam, W, H }) => {
	if (b > CUE.world + 0.3) return null;
	const mid: [number, number] = [W / 2, H / 2];
	const len = Math.min(W * 0.5, 900);
	const drawn = span(b, CUE.draw, CUE.draw + 1.6);
	const straight = line([mid[0] - len / 2, mid[1]], [mid[0] - len / 2 + len * Math.max(drawn, 0.001), mid[1]]);
	// It comes a little nearer all the while, so nothing ever stands still.
	const knot = knotPts(mid[0], mid[1] - 20, Math.min(W, H) * 0.42 * (1 + 0.07 * clamp(b / CUE.star)));
	const [ix, iy] = iconOf(DRUM);
	const [sx, sy] = toFrame(cam, ix, iy, W, H);
	const star = shapePts('star', sx, sy, (DRUM.icon / 2 - DRUM.icon / 9) * cam.z);
	const tie = span(b, CUE.tie, CUE.tie + 1);
	const loose = span(b, CUE.star, CUE.star + 1);
	let p: Pts = loose > 0 ? between(knot, star, loose) : tie > 0 ? between(straight, knot, tie) : straight;
	// A twang once it's tied.
	const since = b - (CUE.tie + 1);
	if (since > 0 && loose === 0) {
		const amp = 12 * Math.exp(-since * 4) * Math.sin(since * 30);
		p = p.map(([x, y], i) => [x, y + amp * Math.sin((i / p.length) * Math.PI)]);
	}
	const weight = 13 + ((DRUM.icon / 13) * cam.z - 13) * loose;
	return (
		<svg width={W} height={H} style={{ position: 'absolute', inset: 0, opacity: 1 - span(b, CUE.world, CUE.world + 0.3) }}>
			<path d={toPath(p)} stroke={mixHex(c.ink, c.thread.apricot, loose)} strokeWidth={weight} fill="none" strokeLinecap="round" strokeLinejoin="round" />
		</svg>
	);
};

/** The wordmark beside the logo once the thread has become it, and where to find loom. */
const EndCard: React.FC<{ b: number; c: Palette; W: number; H: number }> = ({ b, c, W, H }) => {
	if (b < CUE.hit) return null;
	const end = endCard(W, H);
	const name = snap((b - CUE.hit) / 0.7);
	const links = snap((b - CUE.links) / 0.6);
	return (
		<AbsoluteFill>
			<div style={{ position: 'absolute', left: end.x + end.em * 0.95, top: end.y - end.em / 2, opacity: clamp(name * 2), transform: `translateX(${(1 - name) * -0.2 * end.em}px)` }}>
				<Wordmark size={end.em} color={c.ink} />
			</div>
			<div style={{ position: 'absolute', left: 0, right: 0, top: end.y + end.em * 0.92, display: 'flex', justifyContent: 'center', gap: end.em * 0.22, fontFamily: mono, fontSize: end.em * 0.15, color: c.ink2, opacity: clamp(links * 3), transform: `translateY(${(1 - links) * 22}px)` }}>
				<span>loom.rip</span>
				<span>aaen.studio</span>
			</div>
		</AbsoluteFill>
	);
};

// ---------------------------------------------------------------------------------------------

/** How long the shutter is open, as a part of a frame: what the camera's flight smears over. */
const SHUTTER = 0.6;

/**
 * The world as the camera sees it, smeared along the way the camera is moving, as a film camera's
 * frame is. It's one blur along one line: the world is turned so that line lies flat, blurred
 * across, and turned back.
 */
const Flight: React.FC<{ stops: Stop[]; b: number; cam: Cam; W: number; H: number; blur: boolean; children: React.ReactNode }> = ({ stops, b, cam, W, H, blur, children }) => {
	const id = useId().replace(/:/g, '');
	// Where the world under the frame's middle is half a frame before and after.
	const half = 0.5 / FPS / beatSeconds();
	const [ax, ay] = toFrame(cameraAt(stops, b - half), cam.x, cam.y, W, H);
	const [zx, zy] = toFrame(cameraAt(stops, b + half), cam.x, cam.y, W, H);
	// A streak that long has the spread of a Gaussian 0.29 of its length.
	const smear = blur ? Math.hypot(zx - ax, zy - ay) * SHUTTER * 0.29 : 0;
	if (smear < 0.6) return <AbsoluteFill>{children}</AbsoluteFill>;
	const angle = Math.atan2(zy - ay, zx - ax);
	// A square that holds the frame whichever way it's turned, with room for the smear.
	const side = Math.ceil(Math.hypot(W, H)) + 600;
	return (
		<>
			<svg width={0} height={0} style={{ position: 'absolute' }}>
				<filter id={id} x="-5%" y="-5%" width="110%" height="110%" colorInterpolationFilters="sRGB">
					<feGaussianBlur stdDeviation={`${smear.toFixed(2)} 0`} />
				</filter>
			</svg>
			<div style={{ position: 'absolute', left: (W - side) / 2, top: (H - side) / 2, width: side, height: side, transform: `rotate(${angle}rad)`, filter: `url(#${id})` }}>
				<div style={{ position: 'absolute', left: (side - W) / 2, top: (side - H) / 2, width: W, height: H, transform: `rotate(${-angle}rad)` }}>{children}</div>
			</div>
		</>
	);
};

const Scene: React.FC<{ vertical: boolean; blur: boolean }> = ({ vertical, blur }) => {
	const frame = useCurrentFrame();
	const b = beatAt(frame);
	const t = frame / FPS;
	const c = colors.dark;
	const [W, H] = vertical ? [1080, 1920] : [1920, 1080];
	const stops = useMemo(() => stopsFor(W, H), [W, H]);
	const cam = cameraAt(stops, b);
	const world = span(b, CUE.star + 0.2, CUE.world);
	const pill = pillAt(b);
	// After the hit the logo keeps time with the music: a small bounce on every beat.
	const bounce = b >= CUE.hit && b < CUE.end - 0.5 ? 1 + 0.016 * Math.exp(-frac(b) * 6) : 1;
	return (
		<AbsoluteFill style={{ background: c.bg, overflow: 'hidden' }}>
			<AbsoluteFill style={{ transform: bounce === 1 ? undefined : `scale(${bounce})` }}>
				{world > 0 ? (
					<AbsoluteFill style={{ opacity: world }}>
						<Flight stops={stops} b={b} cam={cam} W={W} H={H} blur={blur}>
							<Ground cam={cam} W={W} H={H} b={b} c={c} />
							<MainThread cam={cam} W={W} H={H} b={b} c={c} />
							{b < CUE.hit + 0.1 ? (
								<div style={{ position: 'absolute', left: 0, top: 0, width: 0, height: 0, transformOrigin: '0 0', transform: `translate(${W / 2}px, ${H / 2}px) rotate(${cam.r}deg) scale(${cam.z}) translate(${-cam.x}px, ${-cam.y}px)` }}>
									{PLACED.map((st) => (b >= st.at - 0.75 && inView(cam, st.cx, st.cy, W, H, 700) ? <StationBlock key={st.id} st={st} b={b} t={t} c={c} /> : null))}
									{pill && inView(cam, pill.x, pill.y, W, H, 300) ? (
										<div style={{ ...pillBox, position: 'absolute', left: pill.x - PILL.w / 2, top: pill.y - PILL.h / 2, width: PILL.w, height: PILL.h, borderRadius: 32, opacity: pill.shown }}>
											<PillLabel />
										</div>
									) : null}
								</div>
							) : null}
						</Flight>
					</AbsoluteFill>
				) : null}
				<Opening b={b} c={c} cam={cam} W={W} H={H} />
				<EndCard b={b} c={c} W={W} H={H} />
			</AbsoluteFill>
		</AbsoluteFill>
	);
};

/** How long the video runs, in frames. */
export const launchFrames = () => Math.ceil((TRACK.start - TRACK.from + CUE.end * beatSeconds()) * FPS);

export const Launch: React.FC<{ vertical?: boolean; music?: string; blur?: boolean }> = ({ vertical = false, music, blur = true }) => {
	const fade = [launchFrames() - (CUE.end - CUE.fade) * beatSeconds() * FPS, launchFrames()];
	return (
		<AbsoluteFill style={{ background: colors.dark.bg }}>
			{music ? <Audio src={staticFile(music)} trimBefore={Math.round(TRACK.from * FPS)} volume={(f) => interpolate(f, fade, [1, 0], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' })} /> : null}
			<Scene vertical={vertical} blur={blur} />
		</AbsoluteFill>
	);
};
