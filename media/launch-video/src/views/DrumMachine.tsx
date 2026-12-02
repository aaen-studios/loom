// A drum machine an agent made as a view: four rows of sixteen steps, the playhead on the music's
// own beat, a tempo, swing and patterns. Drawn in loom's tokens, as a Weft view is.

import React from 'react';
import { Palette, ThreadColor } from '../tokens';
import { mix } from '../ui/Chat';
import { mono, ui } from '../ui/type';

export interface DrumRow {
	name: string;
	color: ThreadColor;
	steps: string;
	/** How hard its hits land, 0 to 1, and how long one rings, in seconds. */
	hard: number;
	ring: number;
}

/**
 * The pattern is the track's own, as scripts/hits.calx hears it bar after bar: the kick on 1 and 3
 * and the eighth after each, the snare on 2 and 4, and the hats on every eighth with one sixteenth
 * more before 3. That one is played late, as swung sixteenths are: SWING of a sixteenth after its
 * place on the grid.
 */
export const ROWS: DrumRow[] = [
	{ name: 'kick', color: 'apricot', steps: 'x.x.....x.x.....', hard: 1, ring: 0.11 },
	{ name: 'snare', color: 'pink', steps: '....x.......x...', hard: 1, ring: 0.13 },
	{ name: 'hat', color: 'sky', steps: 'x.x.x.xxx.x.x.x.', hard: 0.6, ring: 0.06 },
	{ name: 'clap', color: 'mint', steps: '............x...', hard: 0.8, ring: 0.1 },
];
export const SWING = 0.3;

/** When a step is played, in sixteenths from its bar's start: the odd ones late. */
const played = (i: number) => i + (i % 2 ? SWING : 0);

/**
 * How much step i of a row is still ringing `at` sixteenths into a bar, 0 to 1: its last hit,
 * dying away. `since` is how many sixteenths the machine has been playing, so nothing rings from
 * before it started, and `sixteenth` how many seconds one lasts.
 */
export function ringing(row: DrumRow, i: number, at: number, since: number, sixteenth: number): number {
	if (row.steps[i] !== 'x') return 0;
	const ago = (((at - played(i)) % 16) + 16) % 16;
	return ago > since || ago > 6 ? 0 : Math.exp((-ago * sixteenth) / row.ring);
}

/** The same for a whole row: its loudest step. */
export const rowRinging = (row: DrumRow, at: number, since: number, sixteenth: number) => Math.max(...[...row.steps].map((_, i) => ringing(row, i, at, since, sixteenth)));

export interface DrumProps {
	/** Pixels per unit: the view is laid out on a 640-wide grid. */
	u: number;
	c: Palette;
	/** Where it is in its bar, in sixteenths (0 to 16), or negative when it's stopped. */
	at?: number;
	/** How many sixteenths it has been playing, and how many seconds a sixteenth lasts. */
	since?: number;
	sixteenth?: number;
	bpm: number;
	/** How round it is, from boxy (0) to soft (1) and round (2). */
	round?: number;
	/** Which thread colour every pad takes, or each row its own. */
	tint?: ThreadColor;
	/** Square pads, or round dots. */
	dots?: boolean;
	/** The title in Geist Mono instead of Geist. */
	monoTitle?: boolean;
}

export const DRUM_W = 640;
export const DRUM_H = 262;

export const DrumMachine: React.FC<DrumProps> = ({ u, c, at = -1, since = 1e6, sixteenth = 0.147, bpm, round = 1, tint, dots = false, monoTitle = false }) => {
	const pad = 26 * u;
	const gap = 6 * u;
	const r = (n: number) => n * u * (round === 0 ? 0.25 : round === 2 ? 2.4 : 1);
	const playing = at >= 0;
	// The step the playhead is on: a swung one starts late, so the one before it lasts till then.
	const whole = Math.floor(at);
	const head = !playing ? -1 : whole % 2 && at - whole < SWING ? whole - 1 : whole;
	return (
		<div
			style={{
				width: DRUM_W * u,
				boxSizing: 'border-box',
				padding: 22 * u,
				borderRadius: r(14),
				background: c.raised,
				border: `${Math.max(1, u)}px solid ${c.line}`,
				fontFamily: ui,
				color: c.ink,
			}}
		>
			<div style={{ display: 'flex', alignItems: 'center', marginBottom: 18 * u }}>
				<div style={{ fontSize: (monoTitle ? 16 : 18) * u, fontWeight: monoTitle ? 500 : 600, letterSpacing: monoTitle ? 0 : '-0.01em', fontFamily: monoTitle ? mono : ui }}>
					drum machine
				</div>
				<div style={{ flex: 1 }} />
				<div style={{ fontFamily: mono, fontSize: 13 * u, color: c.ink2, marginRight: 12 * u }}>{bpm} bpm</div>
				<div
					style={{
						width: 32 * u,
						height: 32 * u,
						borderRadius: round === 0 ? r(8) : 16 * u,
						background: c.button,
						display: 'flex',
						alignItems: 'center',
						justifyContent: 'center',
					}}
				>
					{playing ? (
						<div style={{ display: 'flex', gap: 3 * u }}>
							<div style={{ width: 3.5 * u, height: 11 * u, background: c.buttonInk, borderRadius: u }} />
							<div style={{ width: 3.5 * u, height: 11 * u, background: c.buttonInk, borderRadius: u }} />
						</div>
					) : (
						<svg width={12 * u} height={12 * u} viewBox="0 0 12 12" style={{ marginLeft: 2 * u }}>
							<path d="M2 1 L11 6 L2 11 Z" fill={c.buttonInk} strokeLinejoin="round" />
						</svg>
					)}
				</div>
			</div>
			{ROWS.map((row) => (
				<div key={row.name} style={{ display: 'flex', alignItems: 'center', marginBottom: gap }}>
					<div style={{ width: 52 * u, fontFamily: mono, fontSize: 12 * u, color: c.ink2 }}>{row.name}</div>
					{[...row.steps].map((s, i) => {
						const on = s === 'x';
						const here = i === head;
						const col = c.thread[tint ?? row.color];
						// A pad lights the moment its drum is hit, as hard as the drum is, and rings out as it does.
						const flash = playing ? row.hard * ringing(row, i, at, since, sixteenth) : 0;
						const lit = flash > 0.02;
						return (
							<div
								key={i}
								style={{
									position: 'relative',
									zIndex: lit ? 1 : 0,
									width: pad,
									height: pad,
									marginLeft: i === 0 ? 0 : i % 4 === 0 ? gap * 2 : gap,
									borderRadius: dots ? pad / 2 : r(6),
									background: on ? (lit ? mix('#ffffff', col, 0.4 * flash) : col) : here ? c.active : c.raised2,
									opacity: on && playing ? 0.62 + 0.38 * Math.min(1, flash * 2.5) : 1,
									boxShadow: lit ? `0 0 ${(6 + 26 * flash) * u}px ${col}` : here && !on ? `inset 0 0 0 ${1.5 * u}px ${c.lineStrong}` : undefined,
									transform: lit ? `scale(${1 + 0.3 * flash})` : undefined,
								}}
							/>
						);
					})}
				</div>
			))}
			<div style={{ display: 'flex', alignItems: 'center', marginTop: 14 * u }}>
				<div style={{ width: 52 * u, fontFamily: mono, fontSize: 12 * u, color: c.ink2 }}>swing</div>
				<div style={{ position: 'relative', width: 170 * u, height: 4 * u, borderRadius: 2 * u, background: c.raised2 }}>
					<div style={{ position: 'absolute', left: 0, top: 0, height: 4 * u, width: 58 * u, borderRadius: 2 * u, background: c.ink2 }} />
					<div
						style={{ position: 'absolute', left: 52 * u, top: -6 * u, width: 16 * u, height: 16 * u, borderRadius: round === 0 ? r(4) : 8 * u, background: c.ink }}
					/>
				</div>
				<div style={{ flex: 1 }} />
				<div style={{ display: 'flex', background: c.raised2, borderRadius: r(8), padding: 3 * u }}>
					{['A', 'B', 'C', 'D'].map((p, i) => (
						<div
							key={p}
							style={{
								width: 30 * u,
								height: 24 * u,
								borderRadius: dots ? pad / 2 : r(6),
								display: 'flex',
								alignItems: 'center',
								justifyContent: 'center',
								fontSize: 12 * u,
								fontWeight: 500,
								background: i === 0 ? c.active : 'transparent',
								color: i === 0 ? c.ink : c.ink3,
							}}
						>
							{p}
						</div>
					))}
				</div>
			</div>
		</div>
	);
};
