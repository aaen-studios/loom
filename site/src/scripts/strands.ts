// The threads drifting across a band (behind the demo, and along the page's last), flat, as the app
// draws them (desktop/src/thread.rs, weave): each its own slow wave, calmer at the edges, so they come
// in from nowhere. Their colours are loom's own blues (--weave-1 to --weave-7) where the page sets
// them, and the agents' thread colours otherwise.
import { now } from './thread';

const TAU = Math.PI * 2;
const COLORS = ['periwinkle', 'mint', 'apricot', 'pink', 'sky', 'gold', 'lavender'];

interface Options {
	/** Where the threads run, from the canvas's top, as a share of its height. */
	mid?: number;
	/** How far apart their lanes are, as a share of its height. */
	spread?: number;
	/** How far each wave reaches from its lane, as a share of its height. */
	reach?: number;
}

/** Draws the threads in canvas while it's on screen. */
export function startStrands(canvas: HTMLCanvasElement, o: Options = {}) {
	const ctx = canvas.getContext('2d');
	if (!ctx) return;
	const midShare = o.mid ?? 0.5;
	const spread = o.spread ?? 0.4;
	const reach = o.reach ?? 0.18;

	let colors: string[] = [];
	const paint = () => {
		const css = getComputedStyle(canvas);
		colors = COLORS.map((c, k) => css.getPropertyValue(`--weave-${k + 1}`).trim() || css.getPropertyValue(`--thread-${c}`).trim() || '#888');
	};

	let W = 0;
	let H = 0;
	let dpr = 1;
	const layout = () => {
		const box = canvas.getBoundingClientRect();
		W = Math.round(box.width);
		H = Math.round(box.height);
		if (!W || !H) return false;
		dpr = Math.min(devicePixelRatio || 1, 2);
		canvas.width = Math.round(W * dpr);
		canvas.height = Math.round(H * dpr);
		return true;
	};

	const reduced = matchMedia('(prefers-reduced-motion: reduce)');
	const n = COLORS.length;
	let edges = new Float64Array(0);
	const frame = () => {
		const t = reduced.matches ? 30 : now();
		const step = 4;
		const count = Math.ceil((W + 40) / step);
		if (edges.length !== count + 1) {
			edges = new Float64Array(count + 1);
			for (let i = 0; i <= count; i++) edges[i] = 0.35 + 0.65 * Math.pow(Math.max(0, Math.sin((Math.PI * i) / count)), 0.6);
		}
		ctx.setTransform(1, 0, 0, 1, 0, 0);
		ctx.clearRect(0, 0, canvas.width, canvas.height);
		ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
		ctx.lineWidth = Math.max(1.8, Math.min(3, W / 520));
		ctx.lineCap = 'round';
		ctx.lineJoin = 'round';
		for (let k = n - 1; k >= 0; k--) {
			const lane = H * (midShare + ((k - (n - 1) / 2) / n) * spread);
			const amp = H * reach * (0.6 + 0.4 * Math.sin(k * 1.7));
			const wave = TAU * (0.8 + 0.35 * Math.cos(k * 0.9));
			const phase = k * 1.37 - TAU * t * (0.03 + 0.015 * Math.abs(Math.sin(k * 2.3)));
			ctx.beginPath();
			for (let i = 0; i <= count; i++) {
				const x = -20 + i * step;
				const y = lane + amp * edges[i] * Math.sin((wave * i) / count + phase);
				if (i) ctx.lineTo(x, y);
				else ctx.moveTo(x, y);
			}
			ctx.strokeStyle = colors[k];
			ctx.stroke();
		}
	};

	// Drawn while it's on screen and the page is showing, 30 frames a second; once with reduced
	// motion.
	let visible = false;
	let raf = 0;
	let drawn = -1;
	const tick = () => {
		raf = 0;
		const at = now();
		if (reduced.matches || at - drawn >= 1 / 30 - 0.004) {
			frame();
			drawn = at;
		}
		if (!reduced.matches && visible && !document.hidden) raf = requestAnimationFrame(tick);
	};
	const kick = () => {
		if (!raf) raf = requestAnimationFrame(tick);
	};

	paint();
	layout();
	new ResizeObserver(() => {
		if (layout()) kick();
	}).observe(canvas);
	new IntersectionObserver((entries) => {
		visible = entries[entries.length - 1].isIntersecting;
		kick();
	}).observe(canvas);
	document.addEventListener('visibilitychange', kick);
	reduced.addEventListener('change', kick);
	// The theme: the footer's switch sets data-theme, and the system's can change under it.
	const repaint = () => {
		paint();
		kick();
	};
	new MutationObserver(repaint).observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
	matchMedia('(prefers-color-scheme: dark)').addEventListener('change', repaint);
}
