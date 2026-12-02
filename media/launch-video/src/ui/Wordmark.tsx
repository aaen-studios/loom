// loom's wordmark: "loom" in Geist SemiBold at its tracking (design/logo/wordmark.svg). The knot
// beside it at the end is the thread the video flew along (src/scenes/Launch.tsx).

import React from 'react';
import { ui } from './type';

export const Wordmark: React.FC<{ size: number; color: string; style?: React.CSSProperties }> = ({ size, color, style }) => (
	<span style={{ fontFamily: ui, fontWeight: 600, fontSize: size, letterSpacing: '-0.035em', color, lineHeight: 1, ...style }}>loom</span>
);
