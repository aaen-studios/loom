// loom's desktop window round a chat, measured off the app itself (a dark window of
// desktop/src/app.rs, at the two sizes the video shows it): the sidebar, or the rail a narrow
// window has, the title bar and the composer, each a piece of its own so the video can slide them
// away. `u` is how many of the frame's pixels one of the app's is. The icons are Lucide's, as in
// the app.

import React, { useId } from 'react';
import { Img, staticFile } from 'remotion';
import { control, layout, Palette, radius, size, ThreadColor } from '../tokens';
import { Mood, Shape, Thread } from './thread';
import { ui } from './type';

export interface WindowAgent {
	name: string;
	color: ThreadColor;
	shape?: Shape;
	/** A tile over the list, as a pinned agent has. */
	pinned?: boolean;
}

/** How far a message keeps from the chat's sides, and the composer from them and from the window's foot. */
export const ROW_SIDE = 68;
export const CHAT_SIDE = 24;
export const COMPOSER = { h: 52, under: 16, over: 24 };
/** A window narrower than this has the rail for a sidebar (desktop/src/rail.rs). */
export const RAIL_UNDER = layout.sidebar + 420;

export const ICONS = {
	plus: 'M5 12h14M12 5v14',
	down: 'm6 9 6 6 6-6',
	globe: 'M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20M2 12h20M2 12a10 10 0 1 0 20 0 10 10 0 1 0-20 0',
	brain: 'M12 18V5M15 13a4.17 4.17 0 0 1-3-4 4.17 4.17 0 0 1-3 4M17.598 6.5A3 3 0 1 0 12 5a3 3 0 1 0-5.598 1.5M17.997 5.125a4 4 0 0 1 2.526 5.77M18 18a4 4 0 0 0 2-7.464M19.967 17.483A4 4 0 1 1 12 18a4 4 0 1 1-7.967-.517M6 18a4 4 0 0 1-2-7.464M6.003 5.125a4 4 0 0 0-2.526 5.77',
	minus: 'M5 12h14',
	square: 'M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z',
	close: 'M18 6 6 18M6 6l12 12',
	side: 'M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM9 3v18',
	smile: 'M15 10V9M16.472 15a6 6 0 0 1-8.943 0M9 10V9M2 12a10 10 0 1 0 20 0 10 10 0 1 0-20 0',
	mic: 'M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3ZM19 10v2a7 7 0 0 1-14 0v-2M12 19v3',
	up: 'm5 12 7-7 7 7M12 19V5',
	wave: 'M2 12c2.5 0 3-5 6-5s3.5 10 7 10 3.5-5 7-5',
	gear: 'M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915M9 12a3 3 0 1 0 6 0 3 3 0 1 0-6 0',
};

export const Icon: React.FC<{ d: string; size: number; color: string }> = ({ d, size: s, color }) => (
	<svg width={s} height={s} viewBox="0 0 24 24" fill="none" stroke={color} strokeWidth={2} strokeLinecap="round" strokeLinejoin="round" style={{ flex: 'none', display: 'block' }}>
		<path d={d} />
	</svg>
);

/** An icon in the middle of a button's box, w by h. */
const Boxed: React.FC<{ d: string; w: number; h?: number; size: number; color: string }> = ({ d, w, h = w, size: s, color }) => (
	<span style={{ display: 'grid', placeItems: 'center', width: w, height: h, flex: 'none' }}>
		<Icon d={d} size={s} color={color} />
	</span>
);

/** loom's mark, small, as the sidebar has it beside the name (design/logo/knot.svg). */
const Mark: React.FC<{ size: number; color: string }> = ({ size: s, color }) => {
	const id = useId().replace(/:/g, '');
	return (
		<svg width={s / 1.2} height={s / 1.2} viewBox="0 0 32 32" fill="none" stroke={color} strokeWidth={3.12} strokeLinecap="round" strokeLinejoin="round" style={{ flex: 'none' }}>
			<mask id={id} maskUnits="userSpaceOnUse" x={0} y={0} width={32} height={32}>
				<rect width={32} height={32} fill="white" />
				<path d="M11.3 21.46 C 13.31 24.25, 16.51 26.25, 20.8 26.25 H23.6" stroke="black" strokeWidth={6.72} />
			</mask>
			<path d="M5.8 26.25 H11.2 C 19.6 26.25, 23.2 19.05, 23.2 13.65 C 23.2 8.25, 19.6 5.25, 16 5.25 C 12.4 5.25, 8.8 8.25, 8.8 13.65" mask={`url(#${id})`} />
			<path d="M8.8 13.65 C 8.8 19.65, 13 26.25, 20.8 26.25 H26.2" />
		</svg>
	);
};

const MASK = (1n << 64n) - 1n;
const YARNS: ThreadColor[] = ['periwinkle', 'apricot', 'mint', 'pink', 'sky', 'gold', 'lavender'];
const mixed = (a: string, b: string, k: number) => {
	const p = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
	const [x, y] = [p(a), p(b)];
	return `#${x.map((v, i) => Math.round(v * k + y[i] * (1 - k)).toString(16).padStart(2, '0')).join('')}`;
};

/**
 * A server's ball of yarn, as site/src/scripts/thread.ts draws it from thread.rs: a soft ball in a
 * pale tint with four strands wound round it, each tilted its own way by a number from its name.
 */
const Yarn: React.FC<{ name: string; size: number; c: Palette }> = ({ name, size: s, c }) => {
	let seed = 0xcbf29ce484222325n;
	for (const byte of new TextEncoder().encode(name)) seed = ((seed ^ BigInt(byte)) * 0x100000001b3n) & MASK;
	const color = c.thread[YARNS[Number(seed % 7n)]];
	let rng = seed | 1n;
	const next = () => {
		rng ^= (rng << 13n) & MASK;
		rng ^= rng >> 7n;
		rng ^= (rng << 17n) & MASK;
		return Number(rng >> 40n) / 2 ** 24;
	};
	const [mid, r] = [s / 2, s * 0.39];
	let strands = '';
	for (let n = 0; n < 4; n++) {
		const tilt = next() * Math.PI * 2;
		const squash = 0.2 + next() * 0.6;
		const [co, sn] = [Math.cos(tilt), Math.sin(tilt)];
		for (let i = 0; i <= 24; i++) {
			const a = (Math.PI * i) / 24;
			const [lx, ly] = [r * 0.92 * Math.cos(a), r * 0.92 * squash * Math.sin(a)];
			strands += `${i ? 'L' : 'M'}${(mid + lx * co - ly * sn).toFixed(2)} ${(mid + lx * sn + ly * co).toFixed(2)}`;
		}
	}
	return (
		<svg width={s} height={s} viewBox={`0 0 ${s} ${s}`} style={{ flex: 'none', display: 'block' }}>
			<circle cx={mid} cy={mid} r={r * 1.04} fill={mixed(color, c.side, 0.22)} />
			<path d={strands} fill="none" stroke={color} strokeWidth={Math.max(s * 0.06, 1.2)} />
		</svg>
	);
};

interface SideProps {
	u: number;
	c: Palette;
	t: number;
	h: number;
	agents: WindowAgent[];
	open: string;
	mood: Mood;
}

/** The sidebar: loom's name, the pinned agents as tiles, the rest as a list, New, and the server. */
export const Sidebar: React.FC<SideProps> = ({ u, c, t, h, agents, open, mood }) => {
	const moodOf = (a: WindowAgent): Mood => (a.name === open ? mood : 'idle');
	const row: React.CSSProperties = { display: 'flex', alignItems: 'center', gap: 12 * u, height: 39 * u, padding: `0 ${12 * u}px`, boxSizing: 'border-box', borderRadius: radius.row * u };
	return (
		<div style={{ width: layout.sidebar * u, height: h, boxSizing: 'border-box', display: 'flex', flexDirection: 'column', background: c.side, borderRight: `${u}px solid ${c.line}`, fontFamily: ui, fontSize: size.body * u, color: c.ink }}>
			<div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', height: layout.titlebar * u, padding: `0 ${11 * u}px 0 ${16 * u}px`, flex: 'none' }}>
				<span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 * u, fontWeight: 600 }}>
					<Mark size={20 * u} color={c.ink} />
					loom
				</span>
				<Boxed d={`${ICONS.side}m7-12-3 3 3 3`} w={control['icon-small'] * u} size={14 * u} color={c.ink3} />
			</div>
			<div style={{ display: 'flex', flexDirection: 'column', gap: 2 * u, flex: 1, padding: `${12 * u}px ${8 * u}px 0` }}>
				<div style={{ display: 'flex', justifyContent: 'center', gap: 4 * u }}>
					{agents
						.filter((a) => a.pinned)
						.map((a) => (
							<div key={a.name} style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', justifyContent: 'center', gap: 4 * u, width: 78 * u, height: 78 * u, boxSizing: 'border-box', borderRadius: radius.card * u, background: a.name === open ? c.active : c.raised }}>
								<Thread w={52 * u} h={36 * u} color={c.thread[a.color]} t={t} shape={a.shape} stroke={2 * u} mood={moodOf(a)} />
								<span style={{ fontSize: size.small * u, fontWeight: 500, lineHeight: 1.3, color: a.name === open ? c.ink : c.ink2 }}>{a.name}</span>
							</div>
						))}
				</div>
				<div style={{ height: u, margin: `${10 * u}px ${8 * u}px ${9.5 * u}px`, background: c.line }} />
				{agents
					.filter((a) => !a.pinned)
					.map((a) => (
						<div key={a.name} style={{ ...row, background: a.name === open ? c.active : undefined }}>
							<Thread w={26 * u} h={(a.shape ? 22 : 10) * u} color={c.thread[a.color]} t={t} shape={a.shape} stroke={1.6 * u} mood={moodOf(a)} />
							<span style={{ fontWeight: 500 }}>{a.name}</span>
						</div>
					))}
				<div style={{ ...row, color: c.ink3 }}>
					<Boxed d={ICONS.plus} w={26 * u} h={22 * u} size={14 * u} color={c.ink3} />
					New
				</div>
			</div>
			<div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', padding: 8 * u, flex: 'none' }}>
				<span style={{ display: 'flex', alignItems: 'center', gap: 12 * u, height: control.server * u, padding: `0 ${8 * u}px` }}>
					<Yarn name="This computer" size={32 * u} c={c} />
					<span style={{ display: 'grid', lineHeight: `${20 * u}px`, whiteSpace: 'nowrap' }}>
						<span style={{ fontSize: size.small * u, fontWeight: 500 }}>This computer</span>
						<span style={{ fontSize: size.caption * u, color: c.ink3 }}>Connected</span>
					</span>
				</span>
				<Boxed d={ICONS.gear} w={control['icon-large'] * u} size={16 * u} color={c.ink3} />
			</div>
		</div>
	);
};

/** The sidebar of a narrow window: the same agents down a rail, the open one in a tile. */
export const Rail: React.FC<SideProps> = ({ u, c, t, h, agents, open, mood }) => {
	const cell: React.CSSProperties = { display: 'grid', placeItems: 'center', width: 40 * u, height: 40 * u, borderRadius: radius.button * u, flex: 'none' };
	const one = (a: WindowAgent) => (
		<div key={a.name} style={{ ...cell, background: a.name === open ? c.active : undefined }}>
			<Thread w={26 * u} h={(a.shape ? 22 : 10) * u} color={c.thread[a.color]} t={t} shape={a.shape} stroke={1.6 * u} mood={a.name === open ? mood : 'idle'} />
		</div>
	);
	return (
		<div style={{ width: layout.rail * u, height: h, boxSizing: 'border-box', display: 'flex', flexDirection: 'column', alignItems: 'center', background: c.side, borderRight: `${u}px solid ${c.line}` }}>
			<div style={{ display: 'grid', placeItems: 'center', height: layout.titlebar * u, flex: 'none' }}>
				<Icon d={`${ICONS.side}m5-12 3 3-3 3`} size={14 * u} color={c.ink3} />
			</div>
			<div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 2 * u, flex: 1, paddingTop: 4 * u }}>
				{agents.filter((a) => a.pinned).map(one)}
				<div style={{ width: 16 * u, height: u, margin: `${5 * u}px 0 ${3 * u}px`, background: c.lineStrong }} />
				{agents.filter((a) => !a.pinned).map(one)}
			</div>
			<div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 19 * u, paddingBottom: 15 * u, flex: 'none' }}>
				<Icon d={ICONS.gear} size={16 * u} color={c.ink3} />
				<Yarn name="This computer" size={32 * u} c={c} />
			</div>
		</div>
	);
};

export interface TitlebarProps {
	u: number;
	c: Palette;
	t: number;
	w: number;
	agent: WindowAgent;
	mood: Mood;
	/** The brain's chip: its icon's file in public/ (scripts/brain.calx fetches it), the model, and the effort. */
	brain: { icon: string; model: string; effort: string };
	/** The mode's chip, in the app's words. */
	mode: string;
}

/**
 * The title bar over the chat: the agent's thread, plain as the header draws it, and its name; the
 * web, the brain's chip and the mode's; and the window's buttons.
 */
export const Titlebar: React.FC<TitlebarProps> = ({ u, c, t, w, agent, mood, brain, mode }) => {
	const chip: React.CSSProperties = { display: 'inline-flex', alignItems: 'center', gap: 4 * u, padding: `${4 * u}px ${8 * u}px`, whiteSpace: 'nowrap', flex: 'none' };
	// The registry's icon is black on nothing: turned to the app's ink, as the app draws it.
	const ink = parseInt(c.ink.slice(1, 3), 16) / 255;
	return (
		<div style={{ width: w, height: layout.titlebar * u, boxSizing: 'border-box', display: 'flex', alignItems: 'center', background: c.bg, borderBottom: `${u}px solid ${c.line}`, fontFamily: ui, fontSize: size.body * u, color: c.ink }}>
			<div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 16 * u, flex: 1, minWidth: 0, padding: `0 ${16 * u}px` }}>
				<span style={{ ...chip, gap: 8 * u, fontWeight: 500 }}>
					<Thread w={26 * u} h={10 * u} color={c.thread[agent.color]} t={t} stroke={1.6 * u} mood={mood} />
					{agent.name}
					<Icon d={ICONS.down} size={12 * u} color={c.ink3} />
				</span>
				<span style={{ display: 'flex', alignItems: 'center', gap: 16 * u, fontSize: size.caption * u, color: c.ink2 }}>
					<Boxed d={ICONS.globe} w={control['icon-small'] * u} size={14 * u} color={c.ink2} />
					<span style={{ ...chip, gap: 6 * u }}>
						<Img src={staticFile(brain.icon)} style={{ width: 12 * u, height: 12 * u, flex: 'none', filter: `invert(${ink.toFixed(3)})` }} />
						<span>
							{brain.model}&nbsp;· {brain.effort}
						</span>
						<Icon d={ICONS.down} size={12 * u} color={c.ink3} />
					</span>
					<span style={chip}>
						{mode}
						<Icon d={ICONS.down} size={12 * u} color={c.ink3} />
					</span>
				</span>
			</div>
			<div style={{ display: 'flex', gap: 2 * u, padding: `0 ${8 * u}px`, flex: 'none' }}>
				{[ICONS.minus, ICONS.square, ICONS.close].map((d) => (
					<Boxed key={d} d={d} w={34 * u} h={28 * u} size={12 * u} color={c.ink3} />
				))}
			</div>
		</div>
	);
};

export interface ComposerProps {
	u: number;
	c: Palette;
	w: number;
	/** What's been typed so far. */
	typed: string;
	caret: boolean;
	agent: string;
	/** Its main button: voice mode while it's empty, Send once something's typed, Stop while the agent answers. */
	main: 'live' | 'send' | 'stop';
	/** How far the main button is pressed in, 0 to 1. */
	press?: number;
}

/** The composer: the +, the words, the smiley, the mic and the main button. */
export const Composer: React.FC<ComposerProps> = ({ u, c, w, typed, caret, agent, main, press = 0 }) => {
	const side = control['icon-composer'] * u;
	return (
		<div style={{ width: w, height: COMPOSER.h * u, boxSizing: 'border-box', display: 'flex', alignItems: 'center', gap: 8 * u, padding: `0 ${12 * u}px`, background: c.raised, border: `${u}px solid ${c.line}`, borderRadius: radius.composer * u, fontFamily: ui, fontSize: size.small * u, color: c.ink }}>
			<Boxed d={ICONS.plus} w={side} size={14 * u} color={c.ink2} />
			<span style={{ display: 'flex', alignItems: 'center', flex: 1, minWidth: 0, height: side, paddingLeft: 2 * u, whiteSpace: 'pre', overflow: 'hidden' }}>
				{typed}
				<span style={{ width: Math.max(1.5, 1.2 * u), height: '1.3em', marginLeft: typed ? 0.5 * u : 0, marginRight: typed ? 0 : -Math.max(1.5, 1.2 * u), background: c.ink, opacity: caret ? 1 : 0, flex: 'none' }} />
				{typed ? null : <span style={{ color: c.ink3 }}>Reply to {agent}</span>}
			</span>
			<Boxed d={ICONS.smile} w={side} size={14 * u} color={c.ink2} />
			<Boxed d={ICONS.mic} w={side} size={14 * u} color={c.ink2} />
			<span style={{ display: 'grid', placeItems: 'center', width: side, height: side, flex: 'none', borderRadius: radius.button * u, background: c.button, transform: `scale(${1 - 0.14 * press})` }}>
				<Icon d={main === 'stop' ? 'M7 5h10a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2z' : main === 'send' ? ICONS.up : ICONS.wave} size={14 * u} color={c.buttonInk} />
			</span>
		</div>
	);
};
