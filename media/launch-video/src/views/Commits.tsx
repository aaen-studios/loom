// loom's own commits a day since the rewrite, from data/commits.json (made by scripts/commits.calx
// from git, so every number is real). The bars grow one by one.

import React from 'react';
import data from '../../data/commits.json';
import { Palette } from '../tokens';
import { mono, ui } from '../ui/type';

/** The rewrite's first day on main (PLAN.md: 0.2 replaced v0.1 from the ground up). */
export const REWRITE = '2026-11-20';
const days = (data.days as [string, number][]).filter(([d]) => d >= REWRITE);
export const REWRITE_COMMITS = days.reduce((n, [, k]) => n + k, 0);
export const COMMIT_DAYS = days.length;

const MONTHS = ['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec'];
const label = (d: string) => `${Number(d.slice(8))} ${MONTHS[Number(d.slice(5, 7)) - 1]}`;

export const COMMITS_W = 560;

export const Commits: React.FC<{ u: number; c: Palette; grown: number; color: string }> = ({ u, c, grown, color }) => {
	const max = Math.max(...days.map(([, k]) => k));
	const chartH = 170;
	// The count goes up as each day's bar comes in, so it's always a real total up to that day.
	const shown = days.slice(0, Math.max(0, Math.min(days.length, Math.round(grown)))).reduce((n, [, k]) => n + k, 0);
	return (
		<div style={{ width: COMMITS_W * u, padding: 22 * u, boxSizing: 'border-box', borderRadius: 14 * u, background: c.raised, border: `${Math.max(1, u)}px solid ${c.line}`, fontFamily: ui, color: c.ink }}>
			<div style={{ fontSize: 13 * u, color: c.ink2 }}>commits to loom since the rewrite</div>
			<div style={{ display: 'flex', alignItems: 'baseline', gap: 10 * u, margin: `${4 * u}px 0 ${16 * u}px` }}>
				<span style={{ fontSize: 40 * u, fontWeight: 600, letterSpacing: '-0.03em' }}>{shown}</span>
				<span style={{ fontFamily: mono, fontSize: 12 * u, color: c.ink3 }}>in {COMMIT_DAYS} days</span>
			</div>
			<div style={{ display: 'flex', alignItems: 'flex-end', gap: 7 * u, height: chartH * u, borderBottom: `${Math.max(1, u)}px solid ${c.line}` }}>
				{days.map(([d, k], i) => {
					const g = Math.max(0, Math.min(1, grown - i));
					const e = 1 - (1 - g) ** 3;
					return <div key={d} style={{ flex: 1, height: `${(k / max) * 100 * e}%`, minHeight: g > 0 ? 3 * u : 0, borderRadius: `${4 * u}px ${4 * u}px 0 0`, background: color }} />;
				})}
			</div>
			<div style={{ display: 'flex', justifyContent: 'space-between', marginTop: 8 * u, fontFamily: mono, fontSize: 11 * u, color: c.ink3 }}>
				<span>{label(days[0][0])}</span>
				<span>{label(days[days.length - 1][0])}</span>
			</div>
		</div>
	);
};
