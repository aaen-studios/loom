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
	/** Where the thread comes from, in the box's pixels (it can be outside it). */
	from: [number, number];
	radius: number;
	/** How many rows of bare weft show before they become the view. */
	band?: number;
	children: React.ReactNode;
}

export function weaveRows(h: number, pitch: number) {
	return Math.ceil(h / pitch);
}

export const Weave: React.FC<WeaveProps> = ({ w, h, progress, color, warp, pitch, from, radius, band = 7, children }) => {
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
	// The thread back to the agent: a slack curve from where it's weaving, down through the bare warp
	// and out to where it comes from, so it never crosses the cloth.
	const drop = Math.min(Math.max(pitch * 3, (h - hy) * 0.5), pitch * 8);
	// A source above the cloth (as a reply's own thread is) is reached round the box's left side:
	// just under the row being woven, across the bare warp, then up outside the box, laid square
	// with soft corners.
	const g = -pitch * 2;
	const r = pitch;
	const under = hy + pitch;
	const f = (n: number) => n.toFixed(1);
	const tail =
		from[1] < hy && from[0] < pitch * 4
			? `M${f(hx)} ${f(hy)} Q ${f(hx)} ${f(under)}, ${f(hx - r)} ${f(under)} L ${f(g + r)} ${f(under)} Q ${f(g)} ${f(under)}, ${f(g)} ${f(under - r)} L ${f(g)} ${f(from[1] + r)} Q ${f(g)} ${f(from[1])}, ${f(g + r)} ${f(from[1])} L ${f(from[0])} ${f(from[1])}`
			: `M${f(hx)} ${f(hy)} C ${f(hx)} ${f(hy + drop)}, ${f(from[0] + Math.abs(hx - from[0]) * 0.45)} ${f(from[1])}, ${from[0]} ${from[1]}`;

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
						strokeOpacity={0.5}
						strokeDasharray={`${pitch * 0.6} ${pitch * 0.6}`}
					/>
					{Array.from({ length: cols }, (_, j) => (
						<line key={j} x1={x0 + j * ws} x2={x0 + j * ws} y1={settledY + 2} y2={h - 2} stroke={warp} strokeOpacity={0.32} strokeWidth={Math.max(1, stroke * 0.35)} />
					))}
					<path d={d} stroke={color} strokeWidth={stroke} strokeLinecap="round" strokeLinejoin="round" />
					<path d={over.join(' ')} stroke={warp} strokeWidth={Math.max(1.2, stroke * 0.55)} strokeOpacity={0.9} strokeLinecap="round" />
					<path d={tail} stroke={color} strokeWidth={stroke * 0.7} strokeLinecap="round" fill="none" />
				</svg>
			)}
		</div>
	);
};
