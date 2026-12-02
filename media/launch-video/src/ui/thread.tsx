// An agent's thread, drawn as site/src/scripts/thread.ts draws it (a port of desktop/src/thread.rs),
// but from the video's clock instead of the page's, so every frame renders the same each time.
// A thread is one line that bends, twists and curls; nothing is ever added to it.

import React from 'react';
import shapes from '../../../../design/generated/shapes.json';
import { motion } from '../tokens';

export type Mood = 'idle' | 'thinking' | 'writing' | 'tool' | 'waiting';
export type Shape = keyof typeof shapes;

const TAU = Math.PI * 2;
const PI = Math.PI;
const fract = (x: number) => x - Math.floor(x);
export const ease = (x: number) => {
	const c = Math.min(1, Math.max(0, x));
	return c * c * (3 - 2 * c);
};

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
	switch (mood) {
		case 'idle': {
			const base = Math.sin(TAU * (u * 1.3 + t * motion.idle.speed)) * motion.idle.amplitude * 2;
			const snap =
				sinceSnap >= 0 && sinceSnap < 1.2
					? motion.snap.amplitude * 2 * Math.exp(-motion.snap.damping * sinceSnap) * Math.sin(TAU * (motion.snap.frequency / 10) * sinceSnap) * Math.sin(PI * u)
					: 0;
			return [0, (base + snap) * room];
		}
		case 'thinking': {
			const head = 0.15 + 0.7 * fract(t * motion.thinking['loop-speed']);
			const [back, lift] = curl(u, head, loopR * 0.8, width);
			const wave = Math.sin(TAU * (u * 2 - t * 0.35)) * motion.thinking.amplitude * 4;
			return [back, wave * room + lift];
		}
		case 'writing': {
			const wl = motion.writing.wavelength * (room / 4);
			return [0, Math.sin(TAU * (x / wl - t * motion.writing.speed)) * motion.writing.amplitude * 2.4 * room * 0.5];
		}
		case 'tool': {
			const swell = Math.sin(PI * fract(u - t * motion.tool['slide-speed'] * 0.5));
			const wavelength = Math.max(room * 1.2, 7);
			return [0, Math.sin(TAU * (x / wavelength - t * motion.tool['slide-speed'] * 2)) * swell * motion.tool.amplitude * 1.6 * room];
		}
		case 'waiting': {
			const breath = 0.85 + 0.15 * Math.sin((TAU * t * motion.waiting['bob-speed']) / 4);
			return curl(u, 0.5, loopR * breath, width);
		}
	}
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

export interface ThreadProps {
	w: number;
	h: number;
	color: string;
	/** Seconds on the video's clock. */
	t: number;
	mood?: Mood;
	/** The mood it eases from, and how far it is from it to mood (0 to 1). */
	from?: Mood;
	k?: number;
	shape?: Shape;
	/** Seconds since it last snapped taut, or negative for none. */
	sinceSnap?: number;
	/** A pluck's strength now, in pixels at its middle. */
	pluck?: number;
	stroke?: number;
	/** How much of it is drawn, from its start (0 to 1), as when it's being tied. */
	drawn?: number;
	style?: React.CSSProperties;
}

/** The path of a thread in its box. */
export function threadPath(p: ThreadProps): string {
	const { w, h, t } = p;
	const mood = p.mood ?? 'idle';
	const from = p.from ?? mood;
	const k = p.k ?? 1;
	const stroke = p.stroke ?? Math.max(2, h / 10);
	const sinceSnap = p.sinceSnap ?? -1;
	const pluck = p.pluck ?? 0;
	if (p.shape) {
		const pts = finer(finer(shapes[p.shape] as number[][]));
		let [sx, sy] = [0.1, 0.1];
		for (const [x, y] of pts) [sx, sy] = [Math.max(sx, Math.abs(x)), Math.max(sy, Math.abs(y))];
		const room = Math.max(h * 0.05, 1);
		const pad = 2 * stroke + room;
		const scale = Math.min((w - pad) / (2 * sx), (h - pad) / (2 * sy));
		const base = pts.map(([x, y]) => [w / 2 + x * scale, h / 2 + y * scale]);
		const along = [0];
		for (let i = 1; i < base.length; i++) along.push(along[i - 1] + Math.hypot(base[i][0] - base[i - 1][0], base[i][1] - base[i - 1][1]));
		const length = Math.max(along[along.length - 1], 1);
		const n = Math.max(2, Math.round(base.length * (p.drawn ?? 1)));
		let d = '';
		for (let i = 0; i < n; i++) {
			const [a, b] = [base[Math.max(i - 1, 0)], base[Math.min(i + 1, base.length - 1)]];
			const dist = Math.max(Math.hypot(b[0] - a[0], b[1] - a[1]), 1e-6);
			const [tx, ty] = [(b[0] - a[0]) / dist, (b[1] - a[1]) / dist];
			const u = along[i] / length;
			const [fa, fu] = bend(from, u, length, room, t, sinceSnap);
			const [ta, tu] = bend(mood, u, length, room, t, sinceSnap);
			const al = fa + (ta - fa) * k;
			const up = fu + (tu - fu) * k + pluck * Math.sin(PI * u);
			d += `${i ? 'L' : 'M'}${(base[i][0] + tx * al + ty * up).toFixed(2)} ${(base[i][1] + ty * al - tx * up).toFixed(2)}`;
		}
		return d;
	}
	const room = Math.max(h / 2 - stroke, 1);
	const steps = Math.max(64, Math.round(w / 2));
	const end = p.drawn ?? 1;
	let d = '';
	for (let i = 0; i <= steps; i++) {
		const u = (end * i) / steps;
		const [ax, ay] = bend(from, u, w, room, t, sinceSnap);
		const [bx, by] = bend(mood, u, w, room, t, sinceSnap);
		const dx = ax + (bx - ax) * k;
		const up = ay + (by - ay) * k + pluck * Math.sin(PI * u);
		d += `${i ? 'L' : 'M'}${(u * w + dx).toFixed(2)} ${(h / 2 - up).toFixed(2)}`;
	}
	return d;
}

export const Thread: React.FC<ThreadProps> = (p) => {
	const stroke = p.stroke ?? Math.max(2, p.h / 10);
	return (
		<svg width={p.w} height={p.h} viewBox={`0 0 ${p.w} ${p.h}`} fill="none" style={{ overflow: 'visible', display: 'block', ...p.style }}>
			<path d={threadPath(p)} stroke={p.color} strokeWidth={stroke} strokeLinecap="round" strokeLinejoin="round" />
		</svg>
	);
};
