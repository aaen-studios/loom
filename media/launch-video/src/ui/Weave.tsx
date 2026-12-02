// A view being woven: the agent's thread runs back and forth across the view's box, over and under
// a warp, one row at a time, and a few rows behind it the cloth becomes the view. It stays one
// thread the whole way: it comes from the agent's thread at `from`, and turns at each edge.

import React from 'react';

export interface WeaveProps {
	w: number;
	h: number;
	/** 0 is an empty frame of warp, 1 is the finished view. */
	progress: number;
	color: string;
	warp: string;
	/** The height of one row of weft, in pixels. */
	pitch: number;
	/** Where the thread comes from, in the box's pixels: a point over the box's top left corner, outside it. */
	from: [number, number];
	/** How wide the agent's thread is where it isn't weft. */
	thread: number;
	radius: number;
	/** How many rows of bare weft show before they become the view. */
	band?: number;
	/** How much of the bare frame has come in, 0 to 1: its warp grows down from the top. */
	enter?: number;
	children: React.ReactNode;
}

export function weaveRows(h: number, pitch: number) {
	return Math.ceil(h / pitch);
}

export const Weave: React.FC<WeaveProps> = ({ w, h, progress, color, warp, pitch, from, thread, radius, band = 7, enter = 1, children }) => {
	const rows = weaveRows(h, pitch);
	const pos = Math.max(0, Math.min(1, progress)) * (rows + band);
	const settled = Math.max(0, Math.min(rows, pos - band));
	const settledY = settled * pitch;
	const feather = pitch * 2.5;
	const ws = pitch * 2.1;
	const amp = pitch * 0.13;
	const stroke = pitch * 0.42;
	const cols = Math.floor(w / ws);
	const x0 = (w - (cols - 1) * ws) / 2;
	const done = progress >= 1;

	// The weft: from the first row not yet the view, to where the thread is now.
	const first = Math.floor(settled);
	const head = Math.min(pos, rows);
	const rowY = (k: number) => (k + 0.5) * pitch;
	const waveAt = (x: number, k: number) => rowY(k) + amp * Math.sin((Math.PI * (x - x0)) / ws + k * Math.PI);
	let d = '';
	let hx = 0;
	let hy = 0;
	if (!done) {
		const step = Math.max(3, pitch / 3);
		for (let k = first; k < Math.ceil(head) && k < rows; k++) {
			const part = Math.min(1, head - k);
			const ltr = k % 2 === 0;
			const n = Math.max(1, Math.round((w * part) / step));
			for (let s = 0; s <= n; s++) {
				const along = (s / n) * w * part;
				const x = ltr ? along : w - along;
				const y = waveAt(x, k);
				if (!d) d = `M${x.toFixed(1)} ${y.toFixed(1)}`;
				else if (s === 0) {
					// The turn at the edge, round the outside, down to this row.
					d += ` A${(pitch / 2).toFixed(1)} ${(pitch / 2).toFixed(1)} 0 0 ${ltr ? 0 : 1} ${x.toFixed(1)} ${y.toFixed(1)}`;
				} else d += ` L${x.toFixed(1)} ${y.toFixed(1)}`;
				hx = x;
				hy = y;
			}
		}
		if (!d) {
			hx = 0;
			hy = rowY(0);
			d = `M${hx} ${hy}`;
		}
	}
	// The thread back to the agent, so it never crosses the cloth: down from where it's weaving to
	// just under that row, across the bare warp to the box's left, up outside the box and in to
	// `from`, laid square with soft corners. It's the agent's own thread, `thread` wide, and
	// thickens into the weft over its first turn.
	const g = from[0] - 26;
	const under = hy + pitch;
	const [ra, rb, rc] = [Math.min(pitch * 0.9, (hx - g) / 2), Math.min(18, (hx - g) / 2, (under - from[1]) / 2), Math.min(16, from[0] - g, (under - from[1]) / 2)];
	const f = (n: number) => n.toFixed(1);
	const tail = `M${f(hx - ra)} ${f(under)} L ${f(g + rb)} ${f(under)} Q ${f(g)} ${f(under)}, ${f(g)} ${f(under - rb)} L ${f(g)} ${f(from[1] + rc)} Q ${f(g)} ${f(from[1])}, ${f(g + rc)} ${f(from[1])} L ${f(from[0])} ${f(from[1])}`;
	// The first turn, in short pieces from the weft's width down to the thread's.
	const turn: { d: string; width: number }[] = [];
	const pieces = 10;
	const at = (u: number): [number, number] => {
		// Down the straight to the corner, then round it.
		const straight = Math.max(0, under - ra - hy);
		const s = u * (straight + ra * 1.5);
		if (s <= straight) return [hx, hy + s];
		const v = Math.min(1, (s - straight) / (ra * 1.5));
		return [hx - ra * v * v, under - ra * (1 - v) * (1 - v)];
	};
	for (let i = 0; i < pieces; i++) {
		const [a, z] = [at(i / pieces), at((i + 1) / pieces)];
		turn.push({ d: `M${f(a[0])} ${f(a[1])} L${f(z[0])} ${f(z[1])}`, width: stroke + (thread - stroke) * ((i + 0.5) / pieces) });
	}

	// Warp over the weft, every other crossing, so it reads as cloth.
	const over: string[] = [];
	if (!done)
		for (let k = first; k < Math.ceil(head) && k < rows; k++)
			for (let j = 0; j < cols; j++) {
				if ((j + k) % 2 === 1) continue;
				const x = x0 + j * ws;
				const ltr = k % 2 === 0;
				const reached = ltr ? x <= (head - k) * w : x >= w - (head - k) * w;
				if (k + 1 > head && !reached) continue;
				over.push(`M${x.toFixed(1)} ${(rowY(k) - pitch * 0.5).toFixed(1)} V${(rowY(k) + pitch * 0.5).toFixed(1)}`);
			}

	return (
		<div style={{ position: 'relative', width: w, height: h }}>
			<div
				style={{
					position: 'absolute',
					inset: 0,
					WebkitMaskImage: done ? undefined : `linear-gradient(to bottom, black ${Math.max(0, settledY - feather)}px, transparent ${settledY}px)`,
				}}
			>
				{children}
			</div>
			{done ? null : (
				<svg width={w} height={h} style={{ position: 'absolute', inset: 0, overflow: 'visible' }} fill="none">
					<rect
						x={0.5}
						y={settledY}
						width={w - 1}
						height={Math.max(0, h - settledY - 0.5)}
						rx={Math.min(radius, (h - settledY) / 2)}
						stroke={warp}
						strokeOpacity={0.5 * enter}
						strokeDasharray={`${pitch * 0.6} ${pitch * 0.6}`}
					/>
					{Array.from({ length: cols }, (_, j) => (
						<line key={j} x1={x0 + j * ws} x2={x0 + j * ws} y1={settledY + 2} y2={settledY + 2 + (h - 4 - settledY) * (1 - (1 - enter) ** 2)} stroke={warp} strokeOpacity={0.32} strokeWidth={Math.max(1, stroke * 0.35)} />
					))}
					<path d={d} stroke={color} strokeWidth={stroke} strokeLinecap="round" strokeLinejoin="round" />
					<path d={over.join(' ')} stroke={warp} strokeWidth={Math.max(1.2, stroke * 0.55)} strokeOpacity={0.9} strokeLinecap="round" />
					{turn.map((piece, i) => (
						<path key={i} d={piece.d} stroke={color} strokeWidth={piece.width} strokeLinecap="round" />
					))}
					<path d={tail} stroke={color} strokeWidth={thread} strokeLinecap="round" strokeLinejoin="round" fill="none" />
				</svg>
			)}
		</div>
	);
};
