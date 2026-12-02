// Lines as points: the two strokes of loom's knot, and what the video does with a line of points
// (evenly spaced points along it, its length, its path).

export type Pts = [number, number][];

/** n points evenly along a polyline. */
export function resample(p: Pts, n: number): Pts {
	const along = [0];
	for (let i = 1; i < p.length; i++) along.push(along[i - 1] + Math.hypot(p[i][0] - p[i - 1][0], p[i][1] - p[i - 1][1]));
	const total = along[along.length - 1] || 1;
	const out: Pts = [];
	let j = 1;
	for (let i = 0; i < n; i++) {
		const s = (i / (n - 1)) * total;
		while (j < p.length - 1 && along[j] < s) j++;
		const seg = along[j] - along[j - 1] || 1;
		const k = (s - along[j - 1]) / seg;
		out.push([p[j - 1][0] + (p[j][0] - p[j - 1][0]) * k, p[j - 1][1] + (p[j][1] - p[j - 1][1]) * k]);
	}
	return out;
}

/**
 * The two strokes of the logo's knot (design/logo/knot.svg) on its 32 grid, centred on (x, y) and
 * s across: the one that rises round the loop, and the one that falls over it and runs out.
 * `fine` samples the curves that many times finer, for when it's drawn large.
 */
export function knotStrokes(x: number, y: number, s: number, fine = 1): [Pts, Pts] {
	const cubic = (p0: number[], p1: number[], p2: number[], p3: number[], count: number): Pts => {
		const n = count * fine;
		return Array.from({ length: n }, (_, i) => {
			const t = i / (n - 1);
			const u = 1 - t;
			return [u * u * u * p0[0] + 3 * u * u * t * p1[0] + 3 * u * t * t * p2[0] + t * t * t * p3[0], u * u * u * p0[1] + 3 * u * u * t * p1[1] + 3 * u * t * t * p2[1] + t * t * t * p3[1]];
		});
	};
	const rising: Pts = [
		[3, 24.5],
		[12, 24.5],
		...cubic([12, 24.5], [19, 24.5], [22, 18.5], [22, 14], 12).slice(1),
		...cubic([22, 14], [22, 9.5], [19, 7], [16, 7], 10).slice(1),
		...cubic([16, 7], [13, 7], [10, 9.5], [10, 14], 10).slice(1),
	];
	const falling: Pts = [...cubic([10, 14], [10, 19], [13.5, 24.5], [20, 24.5], 12), [29, 24.5]];
	const place = (g: Pts): Pts => g.map(([gx, gy]) => [x + ((gx - 16) / 32) * s, y + ((gy - 16) / 32) * s]);
	return [place(rising), place(falling)];
}

/** How long a polyline is. */
export const lengthOf = (p: Pts) => p.slice(1).reduce((n, q, i) => n + Math.hypot(q[0] - p[i][0], q[1] - p[i][1]), 0);

export const toPath = (p: Pts) => p.map(([x, y], i) => `${i ? 'L' : 'M'}${x.toFixed(1)} ${y.toFixed(1)}`).join(' ');
