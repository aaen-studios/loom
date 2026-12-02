// Noughts and crosses between two agents, as a view: Moss plays crosses in its colour, Juniper
// noughts in its, one move on each beat. `moves` is how many have been played (fractions draw the
// next one on), and `struck` how much of the line through the winning three is drawn.

import React from 'react';
import { Palette } from '../tokens';
import { Thread } from '../ui/thread';
import { mono, ui } from '../ui/type';

export const NOUGHTS_W = 360;

/** The game, move by move: Moss (x) starts, makes two threats at once, and wins down the left column. */
export const GAME = [4, 1, 0, 8, 6, 2, 3];
const WIN = [0, 3, 6];
export const WIN_AT = 7;

export const Noughts: React.FC<{ u: number; c: Palette; t: number; moves: number; struck?: number }> = ({ u, c, t, moves, struck = 0 }) => {
	const cell = 92;
	const gap = 8;
	const played = GAME.slice(0, Math.ceil(moves));
	// moves runs one past the last move, so the win shows a moment after it lands.
	const won = moves >= WIN_AT + 0.6;
	const turn = played.length % 2 === 0 ? 'Moss' : 'Juniper';
	return (
		<div style={{ width: NOUGHTS_W * u, padding: 22 * u, boxSizing: 'border-box', borderRadius: 14 * u, background: c.raised, border: `${Math.max(1, u)}px solid ${c.line}`, fontFamily: ui, color: c.ink }}>
			<div style={{ display: 'flex', alignItems: 'center', gap: 8 * u, marginBottom: 16 * u, fontSize: 14 * u, fontWeight: 500 }}>
				<Thread w={18 * u} h={16 * u} color={c.thread.mint} t={t} shape="heart" stroke={1.8 * u} />
				<span>Moss</span>
				<span style={{ color: c.ink3, fontFamily: mono, fontSize: 12 * u }}>vs</span>
				<Thread w={18 * u} h={16 * u} color={c.thread.sky} t={t} shape="yarn" stroke={1.8 * u} />
				<span>Juniper</span>
			</div>
			<div style={{ position: 'relative', display: 'grid', gridTemplateColumns: `repeat(3, ${cell * u}px)`, gap: gap * u }}>
				{Array.from({ length: 9 }, (_, i) => {
					const at = GAME.indexOf(i);
					const k = at < 0 ? 0 : Math.max(0, Math.min(1, moves - at));
					const cross = at % 2 === 0;
					const col = cross ? c.thread.mint : c.thread.sky;
					const lit = won && WIN.includes(i);
					return (
						<div key={i} style={{ width: cell * u, height: cell * u, borderRadius: 10 * u, background: lit ? c.active : c.raised2, display: 'flex', alignItems: 'center', justifyContent: 'center' }}>
							{k > 0 ? (
								<svg width={54 * u} height={54 * u} viewBox="0 0 54 54" fill="none" stroke={col} strokeWidth={7} strokeLinecap="round" style={{ transform: `scale(${0.7 + 0.3 * Math.min(1, k * 1.6)})` }}>
									{cross ? (
										<>
											<path d="M10 10 L44 44" pathLength={1} strokeDasharray="1 1" strokeDashoffset={1 - Math.min(1, k * 2)} />
											<path d="M44 10 L10 44" pathLength={1} strokeDasharray="1 1" strokeDashoffset={1 - Math.max(0, Math.min(1, k * 2 - 1))} />
										</>
									) : (
										<circle cx={27} cy={27} r={17} pathLength={1} strokeDasharray="1 1" strokeDashoffset={1 - k} transform="rotate(-90 27 27)" />
									)}
								</svg>
							) : null}
						</div>
					);
				})}
				{struck > 0 ? (
					<svg width={cell * u} height={(cell * 3 + gap * 2) * u} style={{ position: 'absolute', left: 0, top: 0 }}>
						<path d={`M${(cell / 2) * u} ${16 * u} V${(cell * 3 + gap * 2 - 16) * u}`} stroke={c.ink} strokeWidth={7 * u} strokeLinecap="round" pathLength={1} strokeDasharray="1 1" strokeDashoffset={1 - struck} />
					</svg>
				) : null}
			</div>
			<div style={{ marginTop: 14 * u, fontSize: 13 * u, color: c.ink2 }}>{won ? 'Moss wins' : `${turn} to play`}</div>
		</div>
	);
};
