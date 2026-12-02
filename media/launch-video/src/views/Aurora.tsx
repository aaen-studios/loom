// A view that's a drawing: the northern lights over a fjord, as an agent draws one on a Weft canvas.
// The lights are curtains of thin strokes in loom's thread colours, moving slowly.

import React from 'react';
import { Palette } from '../tokens';

export const AURORA_W = 640;
export const AURORA_H = 320;

/** The same stars each frame: a small hash of their number. */
const rand = (n: number) => {
	const x = Math.sin(n * 127.1 + 311.7) * 43758.5453;
	return x - Math.floor(x);
};

export const Aurora: React.FC<{ u: number; c: Palette; t: number }> = ({ u, c, t }) => {
	const w = AURORA_W;
	const h = AURORA_H;
	const horizon = 228;
	const curtains = [
		{ color: c.thread.mint, base: 150, amp: 26, len: 92, phase: 0, speed: 0.12 },
		{ color: c.thread.teal, base: 120, amp: 20, len: 70, phase: 1.7, speed: 0.09 },
		{ color: c.thread.lavender, base: 96, amp: 16, len: 54, phase: 3.1, speed: 0.15 },
	];
	const strokes: React.ReactNode[] = [];
	curtains.forEach((cu, ci) => {
		for (let x = 0; x <= w; x += 3) {
			const y = cu.base + cu.amp * Math.sin(x / 70 + cu.phase + t * cu.speed * 6) + 10 * Math.sin(x / 23 + t * 0.8 + ci);
			const len = cu.len * (0.55 + 0.45 * Math.sin(x / 41 + t * 1.3 + cu.phase) ** 2);
			const fade = Math.min(1, Math.min(x, w - x) / 90);
			strokes.push(<rect key={`${ci}-${x}`} x={x - 1.2} y={y - len} width={2.4} height={len} fill={`url(#cu${ci})`} opacity={0.6 * fade} />);
		}
	});
	const stars = Array.from({ length: 70 }, (_, i) => ({
		x: rand(i) * w,
		y: rand(i + 99) * (horizon - 40),
		r: 0.5 + rand(i + 7) * 1.1,
		a: 0.3 + 0.7 * Math.abs(Math.sin(t * (0.6 + rand(i + 3)) + i)),
	}));
	const ridge = 'M0 228 L40 196 L82 210 L130 168 L176 200 L214 182 L250 214 L300 228 Z';
	const ridge2 = 'M330 228 L380 206 L428 176 L470 190 L520 150 L566 188 L604 176 L640 198 L640 228 Z';
	return (
		<div style={{ width: w * u, height: h * u, borderRadius: 14 * u, overflow: 'hidden', border: `${Math.max(1, u)}px solid ${c.line}` }}>
			<svg width={w * u} height={h * u} viewBox={`0 0 ${w} ${h}`}>
				<defs>
					<linearGradient id="sky" x1="0" y1="0" x2="0" y2="1">
						<stop offset="0" stopColor="#04060c" />
						<stop offset="1" stopColor="#0c1a2a" />
					</linearGradient>
					{curtains.map((cu, i) => (
						<linearGradient key={i} id={`cu${i}`} x1="0" y1="0" x2="0" y2="1">
							<stop offset="0" stopColor={cu.color} stopOpacity={0} />
							<stop offset="0.75" stopColor={cu.color} stopOpacity={0.9} />
							<stop offset="1" stopColor={cu.color} stopOpacity={0.2} />
						</linearGradient>
					))}
					<filter id="glow" x="-10%" y="-30%" width="120%" height="160%">
						<feGaussianBlur stdDeviation="2.2" />
					</filter>
				</defs>
				<rect width={w} height={h} fill="url(#sky)" />
				{stars.map((s, i) => (
					<circle key={i} cx={s.x} cy={s.y} r={s.r} fill="#e9ecff" opacity={s.a} />
				))}
				<g filter="url(#glow)">{strokes}</g>
				<rect y={horizon} width={w} height={h - horizon} fill="#060a12" />
				{/* The lights again in the water, faint and broken by small waves. */}
				<g transform={`translate(0 ${2 * horizon}) scale(1 -1)`} opacity={0.22} filter="url(#glow)">
					{strokes.filter((_, i) => i % 3 === 0)}
				</g>
				<path d={ridge} fill="#02040a" />
				<path d={ridge2} fill="#02040a" />
				<g transform={`translate(0 ${2 * horizon}) scale(1 -1)`} opacity={0.6}>
					<path d={ridge} fill="#03060d" />
					<path d={ridge2} fill="#03060d" />
				</g>
				{Array.from({ length: 9 }, (_, i) => (
					<line key={i} x1={40 + i * 66 + 8 * Math.sin(t + i)} x2={80 + i * 66 + 8 * Math.sin(t + i)} y1={244 + i * 7} y2={244 + i * 7} stroke="#1b2a3d" strokeWidth={1} />
				))}
			</svg>
		</div>
	);
};
