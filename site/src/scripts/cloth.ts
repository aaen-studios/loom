// The cloth along the foot of every page: loom's knot and its name woven into it, as a jacquard
// loom weaves a picture. Where the picture is, the weft goes over the warp, in loom's blues (the
// knot in ink); elsewhere the warp shows, every other cell the pale weft over it. It's woven a row
// at a time as the page comes to its end, the shuttle carrying the weft across the row being woven,
// one way and then the other; scrolling back up unweaves it, and at the very end of the page it
// finishes by itself. With reduced motion it's simply woven.

/** The knot as the logo draws it (src/components/Knot.astro), in its 32 by 32 box. */
const KNOT = 'M5.8 26.25 H11.2 C 19.6 26.25, 23.2 19.05, 23.2 13.65 C 23.2 8.25, 19.6 5.25, 16 5.25 C 12.4 5.25, 8.8 8.25, 8.8 13.65 C 8.8 19.65, 13 26.25, 20.8 26.25 H26.2';
const WORD = 'loom';

type Cell = 0 | 1 | 2;

export function startCloth(canvas: HTMLCanvasElement) {
	const ctx = canvas.getContext('2d');
	if (!ctx) return;
	const reduced = matchMedia('(prefers-reduced-motion: reduce)');

	let colors = { warp: '', pale: '', ink: '', weft: [] as string[], shuttle: '' };
	const paint = () => {
		const css = getComputedStyle(canvas);
		const v = (name: string) => css.getPropertyValue(name).trim();
		colors = {
			warp: v('--cloth-warp'),
			pale: v('--cloth-pale'),
			ink: v('--ink'),
			weft: [v('--weave-1'), v('--weave-2'), v('--weave-5'), v('--weave-6')],
			shuttle: v('--ink'),
		};
	};

	// The picture: the knot and the word drawn small, a pixel to a cell, and read back.
	let cell = 8;
	let cols = 0;
	let rows = 0;
	let W = 0;
	let pattern: Cell[] = [];
	const layout = () => {
		W = Math.round(canvas.getBoundingClientRect().width);
		if (!W) return false;
		cell = W < 640 ? 5 : 8;
		cols = Math.floor(W / cell);
		const small = document.createElement('canvas');
		const g = small.getContext('2d');
		if (!g) return false;
		const family = getComputedStyle(document.body).fontFamily;
		// As tall as it can be, up to 30 rows, with the picture no wider than most of the cloth.
		let ww = 0;
		const across = (r: number) => {
			g.font = `600 ${r * 1.02}px ${family}`;
			ww = g.measureText(WORD).width;
			return r * 0.95 + r * 0.28 + ww;
		};
		rows = 30;
		while (rows > 8 && across(rows) > cols * 0.86) rows--;
		const dpr = Math.min(devicePixelRatio || 1, 2);
		canvas.style.height = `${rows * cell}px`;
		canvas.width = Math.round(W * dpr);
		canvas.height = Math.round(rows * cell * dpr);
		ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
		small.width = cols;
		small.height = rows;
		g.font = `600 ${rows * 1.02}px ${family}`;
		const kw = rows * 0.95;
		const gap = rows * 0.28;
		const x0 = Math.round((cols - (kw + gap + ww)) / 2);
		g.save();
		g.translate(x0, 0);
		g.scale(kw / 32, rows / 32);
		// Beside the word the knot is drawn at 1/1.2 of its box, about its middle, its loop on
		// the l's height (design/logo/README.md).
		g.translate(16, 15.75);
		g.scale(1 / 1.2, 1 / 1.2);
		g.translate(-16, -15.75);
		g.lineWidth = 3.84;
		g.lineCap = 'round';
		g.strokeStyle = '#f00';
		g.stroke(new Path2D(KNOT));
		g.restore();
		g.fillStyle = '#00f';
		g.fillText(WORD, x0 + kw + gap, rows * 0.82);
		const px = g.getImageData(0, 0, cols, rows).data;
		pattern = new Array(cols * rows);
		for (let i = 0; i < cols * rows; i++) pattern[i] = px[i * 4 + 3] < 90 ? 0 : px[i * 4] > px[i * 4 + 2] ? 2 : 1;
		return true;
	};

	// How far it's woven, in rows: where the page is, and where it's going.
	let now = 0;
	let target = 0;
	const aim = () => {
		if (reduced.matches) return rows;
		const box = canvas.getBoundingClientRect();
		const end = scrollY + innerHeight >= document.documentElement.scrollHeight - 2;
		const seen = (innerHeight - box.top) / (box.height + 120);
		return end ? rows : Math.max(0, Math.min(rows, seen * rows));
	};

	const draw = () => {
		ctx.clearRect(0, 0, W, rows * cell);
		const H = rows * cell;
		ctx.fillStyle = colors.warp;
		for (let x = 0; x < cols; x++) ctx.fillRect(x * cell + cell / 2 - 1, 0, 2, H);
		const full = Math.floor(now);
		for (let y = 0; y < full; y++) {
			for (let x = 0; x < cols; x++) {
				const v = pattern[y * cols + x];
				const cx = x * cell;
				const cy = y * cell;
				if (v) {
					ctx.fillStyle = v === 2 ? colors.ink : colors.weft[(x + y * 3) % colors.weft.length];
					ctx.beginPath();
					ctx.roundRect(cx, cy + 1.5, cell, cell - 3, 2);
					ctx.fill();
				} else if ((x + y) % 2 === 0) {
					ctx.fillStyle = colors.pale;
					ctx.fillRect(cx, cy + 3, cell, cell - 6);
				}
			}
		}
		// The row being woven: the weft as far as the shuttle, which goes one way on a row and back
		// on the next.
		const part = now - full;
		if (full < rows && part > 0.02) {
			const y = full * cell + cell / 2;
			const forth = full % 2 === 0;
			const sx = forth ? part * W : (1 - part) * W;
			ctx.strokeStyle = colors.weft[1];
			ctx.lineWidth = 2;
			ctx.beginPath();
			ctx.moveTo(forth ? 0 : W, y);
			ctx.lineTo(sx, y);
			ctx.stroke();
			const s = cell / 8;
			ctx.save();
			ctx.translate(sx, y);
			ctx.scale(forth ? s : -s, s);
			ctx.fillStyle = colors.shuttle;
			ctx.fill(new Path2D('M-34 0 Q -22 -9 -8 -9 H 26 Q 38 -9 50 0 Q 38 9 26 9 H -8 Q -22 9 -34 0 Z'));
			ctx.fillStyle = colors.weft[0];
			ctx.beginPath();
			ctx.roundRect(-4, -3.5, 26, 7, 3.5);
			ctx.fill();
			ctx.restore();
		}
	};

	let raf = 0;
	const tick = () => {
		raf = 0;
		const diff = target - now;
		now = Math.abs(diff) < 0.01 ? target : now + diff * 0.12;
		draw();
		if (now !== target) raf = requestAnimationFrame(tick);
	};
	const kick = () => {
		target = aim();
		if (reduced.matches) {
			now = target;
			draw();
			return;
		}
		if (!raf && now !== target) raf = requestAnimationFrame(tick);
	};

	const start = () => {
		paint();
		if (!layout()) return;
		target = aim();
		now = reduced.matches ? target : 0;
		draw();
		kick();
	};
	document.fonts.ready.then(start);
	addEventListener('scroll', kick, { passive: true });
	addEventListener('resize', () => {
		if (layout()) {
			now = target = aim();
			draw();
		}
	});
	reduced.addEventListener('change', kick);
	const repaint = () => {
		paint();
		draw();
	};
	new MutationObserver(repaint).observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
	matchMedia('(prefers-color-scheme: dark)').addEventListener('change', repaint);
}
