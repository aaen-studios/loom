// The small views agents make along the way. Each has a fixed size in the world's pixels and is
// drawn in loom's tokens. `since` is in beats from when its agent started on it, so each moves with
// the music, and `t` is the video's clock in seconds.

import React from 'react';
import { beatSeconds } from '../beat';
import { Palette, ThreadColor } from '../tokens';
import { mono, ui } from '../ui/type';

export interface MiniProps {
	c: Palette;
	since: number;
	t: number;
	/** Its agent's colour. */
	color: string;
}

/** The same number for the same n, from 0 to 1. */
const rand = (n: number) => {
	const x = Math.sin(n * 127.1 + 311.7) * 43758.5453;
	return x - Math.floor(x);
};
const clamp = (x: number, a = 0, b = 1) => Math.min(b, Math.max(a, x));
const frac = (x: number) => x - Math.floor(x);
const card = (c: Palette, w: number, h: number): React.CSSProperties => ({
	width: w,
	height: h,
	boxSizing: 'border-box',
	borderRadius: 16,
	background: c.raised,
	border: `1.5px solid ${c.line}`,
	fontFamily: ui,
	color: c.ink,
	position: 'relative',
});

// ---------------------------------------------------------------------------------------------
// The weather in Voss, as design/weft/gallery/weather.weft has it, with the snow falling.

export const WEATHER = { w: 380, h: 250 };
export const Weather: React.FC<MiniProps> = ({ t }) => (
	<div style={{ ...WEATHER, borderRadius: 20, overflow: 'hidden', position: 'relative', background: 'linear-gradient(135deg, #0369a1, #3730a3)', fontFamily: ui, color: '#fff', padding: 24, boxSizing: 'border-box' }}>
		<svg width={WEATHER.w} height={WEATHER.h} style={{ position: 'absolute', inset: 0 }}>
			{Array.from({ length: 46 }, (_, i) => (
				<circle key={i} cx={rand(i) * WEATHER.w + 8 * Math.sin(t * 1.5 + i)} cy={((rand(i + 9) * 270 + t * (50 + rand(i + 50) * 70)) % 270) - 10} r={1.5 + rand(i + 3) * 2.2} fill="#fff" opacity={0.35 + 0.6 * rand(i + 5)} />
			))}
		</svg>
		<div style={{ position: 'relative' }}>
			<div style={{ fontSize: 17, opacity: 0.8 }}>Voss · Saturday</div>
			<div style={{ fontSize: 68, fontWeight: 600, lineHeight: 1.1, letterSpacing: '-0.03em' }}>-4°</div>
			<div style={{ fontSize: 16, marginTop: 4 }}>Snow from 14:00, about 12 cm.</div>
			<div style={{ display: 'flex', justifyContent: 'space-between', marginTop: 16, fontSize: 15 }}>
				{[
					['09', '-7°'],
					['12', '-5°'],
					['15', '-4°'],
					['18', '-6°'],
				].map(([hour, temp]) => (
					<div key={hour} style={{ textAlign: 'center' }}>
						<div style={{ opacity: 0.75 }}>{hour}</div>
						<div style={{ fontWeight: 500 }}>{temp}</div>
					</div>
				))}
			</div>
		</div>
	</div>
);

// ---------------------------------------------------------------------------------------------
// A button that throws confetti, pressed on every half beat.

export const CONFETTI = { w: 380, h: 250 };
export const Confetti: React.FC<MiniProps> = ({ c, since }) => {
	const names = Object.keys(c.thread) as ThreadColor[];
	const bits: React.ReactNode[] = [];
	const newest = Math.floor(since * 2);
	for (let burst = Math.max(0, newest - 2); burst <= newest; burst++) {
		const age = (since - burst / 2) * beatSeconds();
		for (let i = 0; i < 30; i++) {
			const seed = burst * 100 + i;
			const a = -Math.PI * (0.12 + 0.76 * rand(seed));
			const v = 380 + 560 * rand(seed + 1);
			const x = CONFETTI.w / 2 + Math.cos(a) * v * age;
			const y = 150 + Math.sin(a) * v * age + 950 * age * age;
			bits.push(
				<rect
					key={seed}
					x={-5}
					y={-8}
					width={10}
					height={16}
					rx={2}
					fill={c.thread[names[seed % names.length]]}
					opacity={clamp(1.4 - age / 0.55)}
					transform={`translate(${x.toFixed(1)} ${y.toFixed(1)}) rotate(${(age * 900 * (rand(seed + 2) - 0.5) + seed * 40).toFixed(0)})`}
				/>,
			);
		}
	}
	const press = since >= 0 ? Math.exp(-frac(since * 2) * 7) : 0;
	return (
		<div style={card(c, CONFETTI.w, CONFETTI.h)}>
			<div style={{ position: 'absolute', left: 0, right: 0, top: 122, display: 'flex', justifyContent: 'center' }}>
				<div style={{ padding: '15px 30px', borderRadius: 14, background: c.button, color: c.buttonInk, fontSize: 22, fontWeight: 600, transform: `scale(${1 - 0.1 * press})` }}>celebrate</div>
			</div>
			<svg width={CONFETTI.w} height={CONFETTI.h} style={{ position: 'absolute', inset: 0, overflow: 'visible' }}>
				{bits}
			</svg>
		</div>
	);
};

// ---------------------------------------------------------------------------------------------
// A colour palette from loom's own thread colours, shuffled on every half beat.

export const PALETTE = { w: 420, h: 230 };
export const PaletteView: React.FC<MiniProps> = ({ c, since }) => {
	const names = Object.keys(c.thread) as ThreadColor[];
	const step = Math.max(0, Math.floor(since * 2));
	const flip = since >= 0 ? frac(since * 2) : 1;
	return (
		<div style={{ ...card(c, PALETTE.w, PALETTE.h), display: 'flex', gap: 10, padding: 18 }}>
			{[0, 1, 2, 3, 4].map((i) => {
				const name = names[(i * 5 + step * 7) % names.length];
				const k = clamp((flip - i * 0.05) * 5);
				return (
					<div key={i} style={{ flex: 1, display: 'flex', flexDirection: 'column', gap: 8 }}>
						<div style={{ flex: 1, borderRadius: 10, background: c.thread[name], transform: `scaleY(${0.7 + 0.3 * k})`, transformOrigin: '50% 100%' }} />
						<div style={{ fontFamily: mono, fontSize: 12.5, color: c.ink2, textAlign: 'center' }}>{c.thread[name]}</div>
					</div>
				);
			})}
		</div>
	);
};

// ---------------------------------------------------------------------------------------------
// What's for dinner: a wheel that spins and lands.

export const WHEEL = { w: 300, h: 330 };
const DINNERS = ['taco', 'pizza', 'ramen', 'curry', 'soup', 'sushi'];
const SLICES: ThreadColor[] = ['apricot', 'sky', 'mint', 'pink', 'gold', 'lavender'];
export const Wheel: React.FC<MiniProps> = ({ c, since }) => {
	const u = clamp(since / 0.45);
	// The first slice ends under the pointer at the top.
	const turn = -120 - 900 * (1 - u) ** 3;
	const r = 112;
	const at = (deg: number, d: number) => [150 + Math.cos((deg * Math.PI) / 180) * d, 138 + Math.sin((deg * Math.PI) / 180) * d];
	return (
		<div style={card(c, WHEEL.w, WHEEL.h)}>
			<svg width={WHEEL.w} height={270} style={{ position: 'absolute', left: 0, top: 0 }}>
				<g transform={`rotate(${turn.toFixed(1)} 150 138)`}>
					{DINNERS.map((name, i) => {
						const [x0, y0] = at(i * 60, r);
						const [x1, y1] = at(i * 60 + 60, r);
						const [tx, ty] = at(i * 60 + 30, r * 0.62);
						return (
							<g key={name}>
								<path d={`M150 138 L${x0} ${y0} A${r} ${r} 0 0 1 ${x1} ${y1} Z`} fill={c.thread[SLICES[i]]} stroke={c.raised} strokeWidth={3} />
								<text x={tx} y={ty} fontFamily={ui} fontSize={16} fontWeight={600} fill="#0b0b0c" textAnchor="middle" dominantBaseline="central" transform={`rotate(${i * 60 + 30} ${tx} ${ty})`}>
									{name}
								</text>
							</g>
						);
					})}
				</g>
				<circle cx={150} cy={138} r={13} fill={c.raised} />
				<path d="M150 34 L139 12 H161 Z" fill={c.ink} strokeLinejoin="round" />
			</svg>
			<div style={{ position: 'absolute', left: 0, right: 0, bottom: 20, textAlign: 'center', fontSize: 28, fontWeight: 600, letterSpacing: '-0.02em', opacity: u >= 1 ? 1 : 0.25 }}>{u >= 1 ? DINNERS[0] : '…'}</div>
		</div>
	);
};

// ---------------------------------------------------------------------------------------------
// A packing list, ticked off one by one.

export const CHECKLIST = { w: 340, h: 286 };
const PACK = ['wool socks', 'matches', 'headlamp', 'chocolate', 'cards'];
export const Checklist: React.FC<MiniProps> = ({ c, since, color }) => (
	<div style={{ ...card(c, CHECKLIST.w, CHECKLIST.h), padding: 22 }}>
		<div style={{ fontSize: 20, fontWeight: 600, marginBottom: 14, letterSpacing: '-0.01em' }}>cabin trip</div>
		{PACK.map((item, i) => {
			const k = clamp((since - 0.06 - i * 0.09) / 0.1);
			return (
				<div key={item} style={{ display: 'flex', alignItems: 'center', gap: 12, height: 40, fontSize: 18, color: k > 0.5 ? c.ink3 : c.ink }}>
					<svg width={24} height={24} viewBox="0 0 24 24" style={{ transform: `scale(${1 + 0.25 * Math.sin(Math.PI * k)})` }}>
						<rect x={2} y={2} width={20} height={20} rx={6} fill={k > 0 ? color : 'none'} stroke={k > 0 ? color : c.lineStrong} strokeWidth={2} />
						<path d="M7 12.5 L10.5 16 L17 8.5" fill="none" stroke="#0b0b0c" strokeWidth={2.6} strokeLinecap="round" strokeLinejoin="round" pathLength={1} strokeDasharray="1 1" strokeDashoffset={1 - k} />
					</svg>
					<span>{item}</span>
				</div>
			);
		})}
	</div>
);

// ---------------------------------------------------------------------------------------------
// A tiny solar system: a canvas drawing that keeps moving.

export const ORBIT = { w: 340, h: 300 };
export const Orbit: React.FC<MiniProps> = ({ c, t }) => {
	const planets: { r: number; size: number; color: ThreadColor; phase: number }[] = [
		{ r: 42, size: 5, color: 'coral', phase: 0.4 },
		{ r: 68, size: 7, color: 'sky', phase: 2.1 },
		{ r: 96, size: 6, color: 'mint', phase: 4.0 },
		{ r: 124, size: 9, color: 'lavender', phase: 5.3 },
	];
	return (
		<div style={{ ...card(c, ORBIT.w, ORBIT.h), background: '#06070c', overflow: 'hidden' }}>
			<svg width={ORBIT.w} height={ORBIT.h}>
				{Array.from({ length: 34 }, (_, i) => (
					<circle key={i} cx={rand(i + 70) * ORBIT.w} cy={rand(i + 140) * ORBIT.h} r={0.6 + rand(i + 12)} fill="#e9ecff" opacity={0.25 + 0.6 * rand(i + 31)} />
				))}
				<circle cx={170} cy={150} r={24} fill={c.thread.gold} opacity={0.18} />
				<circle cx={170} cy={150} r={13} fill={c.thread.gold} />
				{planets.map((p) => {
					// Nearer ones go round faster, as Kepler has it.
					const a = p.phase + t * 60 * p.r ** -1.5 * 6;
					const [x, y] = [170 + Math.cos(a) * p.r, 150 + Math.sin(a) * p.r * 0.92];
					return (
						<g key={p.r}>
							<ellipse cx={170} cy={150} rx={p.r} ry={p.r * 0.92} fill="none" stroke="#2a2f45" strokeWidth={1.2} />
							<circle cx={x} cy={y} r={p.size} fill={c.thread[p.color]} />
						</g>
					);
				})}
			</svg>
		</div>
	);
};

// ---------------------------------------------------------------------------------------------
// A cube, turning.

export const CUBE = { w: 280, h: 260 };
export const Cube: React.FC<MiniProps> = ({ c, t, color }) => {
	const [ay, ax] = [t * 2.3, t * 1.4 + 0.5];
	const corners = Array.from({ length: 8 }, (_, i) => {
		let [x, y, z] = [i & 1 ? 1 : -1, i & 2 ? 1 : -1, i & 4 ? 1 : -1];
		[x, z] = [x * Math.cos(ay) + z * Math.sin(ay), -x * Math.sin(ay) + z * Math.cos(ay)];
		[y, z] = [y * Math.cos(ax) - z * Math.sin(ax), y * Math.sin(ax) + z * Math.cos(ax)];
		const depth = 3.6 / (3.6 + z);
		return [140 + x * 66 * depth, 130 + y * 66 * depth, depth];
	});
	const edges: [number, number][] = [];
	for (let i = 0; i < 8; i++) for (const bit of [1, 2, 4]) if (!(i & bit)) edges.push([i, i | bit]);
	return (
		<div style={card(c, CUBE.w, CUBE.h)}>
			<svg width={CUBE.w} height={CUBE.h}>
				{edges.map(([a, b]) => (
					<line key={`${a}-${b}`} x1={corners[a][0]} y1={corners[a][1]} x2={corners[b][0]} y2={corners[b][1]} stroke={color} strokeWidth={3 * ((corners[a][2] + corners[b][2]) / 2)} strokeLinecap="round" opacity={0.45 + 0.5 * ((corners[a][2] + corners[b][2]) / 2 - 0.7)} />
				))}
				{corners.map(([x, y, d], i) => (
					<circle key={i} cx={x} cy={y} r={4.5 * d} fill={c.ink} />
				))}
			</svg>
		</div>
	);
};

// ---------------------------------------------------------------------------------------------
// A clock whose second hand ticks on every thirty-second.

export const CLOCK = { w: 260, h: 260 };
export const Clock: React.FC<MiniProps> = ({ c, since, color }) => {
	const tick = Math.max(0, since * 8);
	const hand = Math.floor(tick) + (1 - Math.exp(-frac(tick) * 9));
	const end = (deg: number, d: number) => [130 + Math.sin((deg * Math.PI) / 180) * d, 130 - Math.cos((deg * Math.PI) / 180) * d];
	return (
		<div style={card(c, CLOCK.w, CLOCK.h)}>
			<svg width={CLOCK.w} height={CLOCK.h} strokeLinecap="round">
				{Array.from({ length: 12 }, (_, i) => {
					const [x0, y0] = end(i * 30, i % 3 === 0 ? 86 : 92);
					const [x1, y1] = end(i * 30, 100);
					return <line key={i} x1={x0} y1={y0} x2={x1} y2={y1} stroke={i % 3 === 0 ? c.ink : c.ink3} strokeWidth={i % 3 === 0 ? 3.5 : 2} />;
				})}
				<line x1={130} y1={130} x2={end(305, 52)[0]} y2={end(305, 52)[1]} stroke={c.ink} strokeWidth={6} />
				<line x1={130} y1={130} x2={end(48, 78)[0]} y2={end(48, 78)[1]} stroke={c.ink} strokeWidth={4.5} />
				<line x1={end(hand * 6 + 180, 18)[0]} y1={end(hand * 6 + 180, 18)[1]} x2={end(hand * 6, 90)[0]} y2={end(hand * 6, 90)[1]} stroke={color} strokeWidth={2.6} />
				<circle cx={130} cy={130} r={6} fill={color} />
			</svg>
		</div>
	);
};

// ---------------------------------------------------------------------------------------------
// Conway's Game of Life, a generation on every sixty-fourth.

export const LIFE = { w: 300, h: 300 };
const SIDE = 18;
const generations: boolean[][] = [];
function life(n: number): boolean[] {
	if (generations.length === 0) {
		const first = new Array<boolean>(SIDE * SIDE).fill(false);
		// An R-pentomino in the middle, and a glider and a blinker beside it.
		for (const [x, y] of [[9, 7], [10, 7], [8, 8], [9, 8], [9, 9], [3, 2], [4, 3], [2, 4], [3, 4], [4, 4], [13, 13], [14, 13], [15, 13]]) first[y * SIDE + x] = true;
		generations.push(first);
	}
	while (generations.length <= n) {
		const prev = generations[generations.length - 1];
		generations.push(
			prev.map((alive, i) => {
				const [x, y] = [i % SIDE, Math.floor(i / SIDE)];
				let near = 0;
				for (const dy of [-1, 0, 1]) for (const dx of [-1, 0, 1]) if ((dx || dy) && prev[((y + dy + SIDE) % SIDE) * SIDE + ((x + dx + SIDE) % SIDE)]) near++;
				return near === 3 || (alive && near === 2);
			}),
		);
	}
	return generations[n];
}
export const Life: React.FC<MiniProps> = ({ c, since, color }) => {
	const cells = life(Math.round(clamp(since * 16, 0, 10)));
	const size = 14;
	return (
		<div style={{ ...card(c, LIFE.w, LIFE.h), padding: 15 }}>
			<svg width={270} height={270}>
				{cells.map((alive, i) => (
					<rect key={i} x={(i % SIDE) * 15} y={Math.floor(i / SIDE) * 15} width={size} height={size} rx={3.5} fill={alive ? color : c.raised2} />
				))}
			</svg>
		</div>
	);
};

// ---------------------------------------------------------------------------------------------
// A pixel editor, painting a heart.

export const PIXEL = { w: 300, h: 330 };
const HEART = ['.xx...xx.', 'xxxx.xxxx', 'xxxxxxxxx', 'xxxxxxxxx', '.xxxxxxx.', '..xxxxx..', '...xxx...', '....x....'];
export const Pixel: React.FC<MiniProps> = ({ c, since }) => {
	const order: [number, number][] = [];
	HEART.forEach((row, y) => [...row].forEach((ch, x) => ch === 'x' && order.push([x + 1, y + 1])));
	const painted = Math.round(clamp((since - 0.05) / 0.4) * order.length);
	const on = new Set(order.slice(0, painted).map(([x, y]) => y * 11 + x));
	const swatches: ThreadColor[] = ['pink', 'coral', 'gold', 'mint', 'sky'];
	return (
		<div style={{ ...card(c, PIXEL.w, PIXEL.h), padding: 18 }}>
			<svg width={264} height={240}>
				{Array.from({ length: 110 }, (_, i) => (
					<rect key={i} x={(i % 11) * 24} y={Math.floor(i / 11) * 24} width={22} height={22} rx={4} fill={on.has(i) ? c.thread.pink : c.raised2} />
				))}
			</svg>
			<div style={{ display: 'flex', gap: 12, marginTop: 14 }}>
				{swatches.map((name, i) => (
					<div key={name} style={{ width: 26, height: 26, borderRadius: 13, background: c.thread[name], boxShadow: i === 0 ? `0 0 0 3px ${c.raised}, 0 0 0 5px ${c.ink}` : undefined }} />
				))}
			</div>
		</div>
	);
};
