// The person's message, as the apps draw it (PLAN.md, Design): a bubble in a breath of the colour
// of the agent it's written to.

import React from 'react';
import { Palette } from '../tokens';
import { ui } from './type';

/** a mixed into b by k (0 to 1), as #rrggbb. */
export function mix(a: string, b: string, k: number): string {
	const p = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
	const [x, y] = [p(a), p(b)];
	return `#${x.map((v, i) => Math.round(y[i] + (v - y[i]) * k).toString(16).padStart(2, '0')).join('')}`;
}

export const PersonBubble: React.FC<{ text: string; agent: string; c: Palette; u: number; style?: React.CSSProperties }> = ({ text, agent, c, u, style }) => (
	<div
		style={{
			alignSelf: 'flex-end',
			maxWidth: 520 * u,
			padding: `${10 * u}px ${15 * u}px`,
			borderRadius: 14 * u,
			borderBottomRightRadius: 5 * u,
			background: mix(agent, c.bubble, 0.2),
			color: c.ink,
			fontFamily: ui,
			fontSize: 15 * u,
			lineHeight: 1.5,
			...style,
		}}
	>
		{text}
	</div>
);
