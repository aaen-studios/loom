// loom's wordmark: "loom" in Geist SemiBold at its tracking (design/logo/wordmark.svg). The knot
// beside it is drawn by the video's own thread (src/scenes/Launch.tsx), from design/logo/knot.svg's
// strokes in src/ui/morph.ts.

import React from 'react';
import { ui } from './type';

export const Wordmark: React.FC<{ size: number; color: string; style?: React.CSSProperties }> = ({ size, color, style }) => (
	<span style={{ fontFamily: ui, fontWeight: 600, fontSize: size, letterSpacing: '-0.035em', color, lineHeight: 1, ...style }}>loom</span>
);
