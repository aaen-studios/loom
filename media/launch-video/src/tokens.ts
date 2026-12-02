// loom's design tokens, read from design/tokens.toml: the same file the apps and the site are
// made from. Only the little TOML it uses is understood: [sections], and key = "string" or number.

import source from '../../../design/tokens.toml';

type Table = Record<string, string | number>;

function parse(text: string): Record<string, Table> {
	const out: Record<string, Table> = {};
	let table: Table = {};
	for (const raw of text.split('\n')) {
		const line = raw.replace(/#(?![0-9a-fA-F]{6}").*$/, '').trim();
		if (!line) continue;
		const section = line.match(/^\[([^\]]+)\]/);
		if (section) {
			table = out[section[1]] ??= {};
			continue;
		}
		const kv = line.match(/^([\w-]+)\s*=\s*(.+)$/);
		if (!kv) continue;
		const value = kv[2].trim();
		table[kv[1]] = value.startsWith('"') ? value.slice(1, value.indexOf('"', 1)) : Number(value);
	}
	return out;
}

const t = parse(source);

export type ThreadColor =
	| 'periwinkle'
	| 'mint'
	| 'apricot'
	| 'pink'
	| 'sky'
	| 'gold'
	| 'lavender'
	| 'grey'
	| 'coral'
	| 'moss'
	| 'teal'
	| 'plum';

export type Theme = 'dark' | 'light';

export interface Palette {
	bg: string;
	side: string;
	raised: string;
	raised2: string;
	hover: string;
	active: string;
	line: string;
	lineStrong: string;
	ink: string;
	ink2: string;
	ink3: string;
	button: string;
	buttonInk: string;
	bubble: string;
	ok: string;
	thread: Record<ThreadColor, string>;
}

const palette = (theme: Theme): Palette => {
	const c = t[`color.${theme}`] as Record<string, string>;
	return {
		bg: c.bg,
		side: c.side,
		raised: c.raised,
		raised2: c['raised-2'],
		hover: c.hover,
		active: c.active,
		line: c.line,
		lineStrong: c['line-strong'],
		ink: c.ink,
		ink2: c['ink-2'],
		ink3: c['ink-3'],
		button: c.button,
		buttonInk: c['button-ink'],
		bubble: c.bubble,
		ok: c.ok,
		thread: t[`thread.color.${theme}`] as Record<ThreadColor, string>,
	};
};

export const colors: Record<Theme, Palette> = { dark: palette('dark'), light: palette('light') };

export const radius = t.radius as Record<string, number>;
export const motion = {
	idle: t['thread.motion.idle'] as Record<string, number>,
	thinking: t['thread.motion.thinking'] as Record<string, number>,
	writing: t['thread.motion.writing'] as Record<string, number>,
	tool: t['thread.motion.tool'] as Record<string, number>,
	waiting: t['thread.motion.waiting'] as Record<string, number>,
	snap: t['thread.motion.snap'] as Record<string, number>,
	pluck: t['thread.motion.pluck'] as Record<string, number>,
	handoff: t['thread.motion.handoff'] as Record<string, number>,
};

/** The app's sizes, in its own pixels. */
export const layout = t.layout as Record<string, number>;
export const control = t.control as Record<string, number>;
export const size = t.size as Record<string, number>;
