// A chat's rows, measured off the desktop app: the person's message in a bubble with a breath of
// the colour of the agent it's written to, an agent's words in a grey one with its thread hanging
// left of the column, its name over the first after a time line, and the line across the chat that
// says when it went on. `u` is how many of the frame's pixels one of the app's is.

import React from 'react';
import { Palette, radius, size } from '../tokens';
import { Mood, Thread } from './thread';
import { ui } from './type';

/** a mixed into b by k (0 to 1), as #rrggbb. */
export function mix(a: string, b: string, k: number): string {
	const p = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
	const [x, y] = [p(a), p(b)];
	return `#${x.map((v, i) => Math.round(y[i] + (v - y[i]) * k).toString(16).padStart(2, '0')).join('')}`;
}

/** A line of a message, and what's round it in its bubble, in the app's pixels. */
const LINE = size.reply * 1.65;
const PAD = [10, 16];
/**
 * How tall a chat's rows are and the gaps between them, in the app's pixels: a bubble of n lines,
 * a time line, the agent's name over a reply, a step's line, and from one row to the next.
 */
export const ROWS = {
	bubble: (lines = 1) => 2 * PAD[0] + lines * LINE,
	time: size.caption * 1.618,
	who: size.small * 1.4,
	step: 22,
	/** Bubble to bubble, a time line to the bubble under it, a bubble to a time line under it. */
	gap: 16,
	afterTime: 6.6,
	beforeTime: 29,
	/** A bubble to the name over the reply under it, and that name to its reply. */
	beforeWho: 16.4,
	afterWho: 9.8,
	/** How far left of the column a reply's thread starts, and how wide it is. */
	hang: 26,
	thread: 14,
};

const bubble = (u: number): React.CSSProperties => ({
	boxSizing: 'border-box',
	padding: `${PAD[0] * u}px ${PAD[1] * u}px`,
	borderRadius: radius.bubble * u,
	fontFamily: ui,
	fontSize: size.reply * u,
	lineHeight: `${LINE * u}px`,
	whiteSpace: 'nowrap',
});

/** What the person wrote: grey with 12 parts in a hundred of the agent's colour, as the app's dark window has it. */
export const PersonBubble: React.FC<{ text: string; agent: string; c: Palette; u: number; style?: React.CSSProperties }> = ({ text, agent, c, u, style }) => (
	<div style={{ ...bubble(u), background: mix(agent, c.bubble, 0.12), color: c.ink, ...style }}>{text}</div>
);

/** What an agent said, a line of `lines` a line: its corner by its thread is tight, as a speech bubble's tail. */
export const Said: React.FC<{ lines: string[]; c: Palette; u: number }> = ({ lines, c, u }) => (
	<div style={{ ...bubble(u), borderTopLeftRadius: radius['bubble-joined'] * u, background: c.bubble, color: c.ink }}>
		{lines.map((text) => (
			<div key={text}>{text}</div>
		))}
	</div>
);

/** Across the chat where it paused, or on a new day: when it went on. */
export const TimeLine: React.FC<{ text: string; c: Palette; u: number }> = ({ text, c, u }) => (
	<div style={{ height: ROWS.time * u, lineHeight: `${ROWS.time * u}px`, textAlign: 'center', fontFamily: ui, fontSize: size.caption * u, color: c.ink3 }}>{text}</div>
);

/** A reply's thread, hung left of the column with its middle `y` down from the row's top. */
export const ReplyThread: React.FC<{ y: number; color: string; t: number; u: number; mood?: Mood }> = ({ y, color, t, u, mood }) => (
	<Thread w={ROWS.thread * u} h={10 * u} color={color} t={t} stroke={1.6 * u} mood={mood} style={{ position: 'absolute', left: -ROWS.hang * u, top: (y - 5) * u }} />
);

/** The agent's name over a reply. */
export const Who: React.FC<{ name: string; c: Palette; u: number }> = ({ name, c, u }) => (
	<div style={{ height: ROWS.who * u, lineHeight: `${ROWS.who * u}px`, fontFamily: ui, fontSize: size.small * u, fontWeight: 500, color: c.ink, whiteSpace: 'nowrap' }}>{name}</div>
);
