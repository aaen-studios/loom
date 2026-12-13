import { automaticFace, characters, lookPath, strands, type Look } from './thread';

const colours = ['periwinkle','lavender','plum','pink','coral','apricot','gold','moss','mint','teal','sky','grey'];
/** The look that shows an agent's own picture, as `shape: "picture"` does on the server. */
const PICTURE = 'picture';

/** Fit the demo stroke in the same square as the strands in shared/shape.calx. */
function fit(points: number[][]) {
	const xs = points.map(p => p[0]), ys = points.map(p => p[1]);
	const left = Math.min(...xs), right = Math.max(...xs), top = Math.min(...ys), bottom = Math.max(...ys);
	const size = Math.max(right - left, bottom - top);
	if (size < 1) return;
	return points.map(([x,y]) => [(2*x-left-right)/size, (2*y-top-bottom)/size]);
}

export function profileLooks(panel: HTMLElement) {
	const get = <T extends Element = HTMLElement>(s: string) => panel.querySelector<T>(s)!;
	const menu = get('[data-draw-menu]');
	const draw = get('[data-draw]');
	const pad = get<SVGSVGElement>('[data-pad]');
	const line = get<SVGPathElement>('[data-pad] > path');
	const looks = new Map<string, Look>();
	const drawings = new Map<string, number[][]>();
	// Each agent's own picture, round, as Save made it, and the agents showing theirs (docs/agents.md,
	// "Its picture"). The rest of the demo keeps showing their automatic Loop.
	const pictures = new Map<string, string>();
	const onPicture = new Set<string>();
	const portrait = get('[data-portrait]');
	const portraitFace = get('[data-portrait-face]');
	const pictureMenu = get('[data-picture-menu]');
	const remove = get('[data-picture-remove]');
	const dialog = get('[data-crop-dialog]');
	const crop = get('[data-crop]');
	const cropImg = get<HTMLImageElement>('[data-crop] img');
	const zoom = get<HTMLInputElement>('[data-zoom]');
	const file = get<HTMLInputElement>('[data-picture-file]');
	const closePictureMenu = () => {
		pictureMenu.hidden = true;
		portrait.setAttribute('aria-expanded','false');
	};
	const close = () => {
		menu.hidden = true;
		draw.setAttribute('aria-expanded','false');
		closePictureMenu();
	};
	draw.onclick = () => {
		if (!menu.hidden) return close();
		menu.hidden = false;
		draw.setAttribute('aria-expanded','true');
		const box = menu.offsetParent as HTMLElement;
		const rect = box.getBoundingClientRect();
		const top = (draw.getBoundingClientRect().bottom - rect.top) * box.offsetHeight / rect.height + 4;
		menu.style.top = `${Math.max(0, Math.min(top, box.clientHeight - menu.offsetHeight - 4))}px`;
	};
	document.addEventListener('pointerdown', e => {
		const t = e.target as Node;
		if (!menu.contains(t) && !draw.contains(t)) {
			menu.hidden = true;
			draw.setAttribute('aria-expanded','false');
		}
		if (!pictureMenu.contains(t) && !portrait.contains(t)) closePictureMenu();
	});
	portrait.onclick = () => {
		if (!pictureMenu.hidden) return closePictureMenu();
		pictureMenu.hidden = false;
		portrait.setAttribute('aria-expanded','true');
	};
	get('[data-picture-upload]').onclick = () => {
		closePictureMenu();
		file.click();
	};
	function edit(id: string, name: string, row: SVGSVGElement, apply: (look: Look, colour: string) => void) {
		const auto = automaticFace(name);
		let colour = row.dataset.color!;
		const face = (look: Look, size: number, large = false) => {
			const svg = row.cloneNode(true) as SVGSVGElement;
			svg.setAttribute('width', String(size));
			svg.setAttribute('height', String(size));
			svg.setAttribute('viewBox','-55 -50 110 100');
			const path = svg.querySelector('path')!;
			path.setAttribute('d',lookPath(look,large));
			path.setAttribute('stroke-width','6.8');
			path.style.stroke = 'var(--tint)';
			return svg;
		};
		const picture = (size: number, ring: boolean) => {
			const img = document.createElement('img');
			img.src = pictures.get(id)!;
			img.alt = '';
			img.width = img.height = size;
			img.className = ring ? 'pic ring' : 'pic';
			return img;
		};
		const refresh = () => {
			const shown = onPicture.has(id) && pictures.has(id);
			const saved = shown ? PICTURE : looks.get(id);
			const look = shown ? auto : saved ?? auto;
			panel.style.setProperty('--tint', `var(--thread-${colour})`);
			get('[data-edit-face]').replaceChildren(shown ? picture(22,true) : face(look,26));
			portraitFace.replaceChildren(shown ? picture(128,true) : face(look,148,true));
			remove.hidden = !pictures.has(id);
			for (const b of panel.querySelectorAll<HTMLElement>('[data-choice]'))
				b.setAttribute('aria-pressed',String(b.dataset.choice === (saved ?? 'Automatic')));
			for (const b of panel.querySelectorAll<HTMLElement>('[data-swatch]'))
				b.setAttribute('aria-pressed',String(b.dataset.swatch === colour));
			const points = drawings.get(id);
			if (points) line.setAttribute('d',`M${points.map(([x,y]) => `${171+x*128} ${140+y*128}`).join('L')}`);
			else line.removeAttribute('d');
			line.style.opacity = !points || saved === points ? '1' : '0.55';
			apply(look,colour);
		};
		const pick = (choice: Look) => {
			onPicture.delete(id);
			if (choice === PICTURE) {
				onPicture.add(id);
				looks.delete(id);
			} else if (choice === 'Automatic') looks.delete(id);
			else looks.set(id,choice);
			refresh();
		};
		const button = (label: string) => {
			const b = document.createElement('button');
			b.type = 'button';
			b.setAttribute('aria-label',label);
			b.title = label;
			return b;
		};
		const choice = (key: string) => {
			const b = button(key[0].toUpperCase() + key.slice(1));
			b.dataset.choice = key;
			b.append(face(key === 'Automatic' ? auto : key, characters.includes(key) ? 34 : 26));
			b.onclick = () => pick(key);
			return b;
		};
		get('[data-characters]').replaceChildren(...characters.map(choice));
		cropping(id, () => pick(PICTURE));
		remove.onclick = () => {
			closePictureMenu();
			pictures.delete(id);
			onPicture.delete(id);
			refresh();
		};
		get('[data-strands]').replaceChildren(...['Automatic',...strands].map(choice));
		get('[data-swatches]').replaceChildren(...colours.map(c => {
			const b = button(c);
			b.dataset.swatch = c;
			b.style.backgroundColor = `var(--thread-${c})`;
			b.onclick = () => { colour = c; refresh(); };
			return b;
		}));
		refresh();

		let stroke: number[][] = [];
		const add = (e: PointerEvent) => {
			const p = new DOMPoint(e.clientX,e.clientY).matrixTransform(pad.getScreenCTM()!.inverse());
			if (stroke.length >= 4000 || p.x < 0 || p.x > 342 || p.y < 0 || p.y > 280) return;
			stroke.push([p.x,p.y]);
			line.setAttribute('d',`M${stroke.join('L')}`);
		};
		pad.onpointerdown = e => {
			if (!e.isPrimary || e.button !== 0) return;
			pad.setPointerCapture(e.pointerId);
			stroke = [];
			line.style.opacity = '1';
			add(e);
		};
		pad.onpointermove = e => { if (pad.hasPointerCapture(e.pointerId)) add(e); };
		pad.onpointerup = e => {
			if (!pad.hasPointerCapture(e.pointerId)) return;
			const points = stroke.length >= 8 ? fit(stroke) : undefined;
			if (points) drawings.set(id,points);
			const saved = drawings.get(id);
			if (saved) pick(saved);
			else refresh();
		};
		pad.onpointercancel = refresh;
	}
	/** Crop picture, a dialog over the window: the picture under a circle, the rest dimmed, to drag,
	 * the zoom, Choose another…, Cancel and Save. Save makes it round, 256 a side, as the instance
	 * does (server/files.calx, agent_picture). */
	function cropping(id: string, saved: () => void) {
		let c: { img: HTMLImageElement; x: number; y: number; zoom: number } | undefined;
		let from: { x: number; y: number } | undefined;
		const show = (on: boolean) => {
			dialog.hidden = !on;
			if (on) close();
		};
		show(false);
		const hole = () => Math.max(40, Math.min(crop.clientWidth, crop.clientHeight) - 40);
		const side = () => Math.min(c!.img.naturalWidth, c!.img.naturalHeight) / c!.zoom;
		const place = () => {
			if (!c) return;
			const half = side() / 2;
			c.x = Math.min(Math.max(c.x, half), c.img.naturalWidth - half);
			c.y = Math.min(Math.max(c.y, half), c.img.naturalHeight - half);
			const k = hole() / side();
			crop.style.setProperty('--hole', `${hole() / 2}px`);
			Object.assign(cropImg.style, {
				width: `${c.img.naturalWidth * k}px`,
				height: `${c.img.naturalHeight * k}px`,
				left: `${crop.clientWidth / 2 - c.x * k}px`,
				top: `${crop.clientHeight / 2 - c.y * k}px`,
			});
		};
		const setZoom = (z: number) => {
			if (!c) return;
			c.zoom = Math.min(Math.max(z, 1), 4);
			zoom.value = String(c.zoom);
			place();
		};
		file.onchange = () => {
			const f = file.files?.[0];
			file.value = '';
			if (!f) return;
			const img = new Image();
			img.onload = () => {
				c = { img, x: img.naturalWidth / 2, y: img.naturalHeight / 2, zoom: 1 };
				cropImg.src = img.src;
				zoom.value = '1';
				show(true);
				place();
			};
			img.src = URL.createObjectURL(f);
		};
		zoom.oninput = () => setZoom(Number(zoom.value));
		crop.onwheel = e => {
			e.preventDefault();
			if (c) setZoom(c.zoom * (1 - e.deltaY / 400));
		};
		crop.onpointerdown = e => {
			if (!e.isPrimary || e.button !== 0) return;
			crop.setPointerCapture(e.pointerId);
			from = { x: e.clientX, y: e.clientY };
		};
		crop.onpointermove = e => {
			if (!c || !from || !crop.hasPointerCapture(e.pointerId)) return;
			const k = hole() / side();
			c.x -= (e.clientX - from.x) / k;
			c.y -= (e.clientY - from.y) / k;
			from = { x: e.clientX, y: e.clientY };
			place();
		};
		crop.onpointerup = crop.onpointercancel = () => { from = undefined; };
		get('[data-crop-another]').onclick = () => file.click();
		get('[data-crop-cancel]').onclick = () => {
			c = undefined;
			show(false);
		};
		get('[data-crop-save]').onclick = () => {
			if (!c) return;
			const canvas = document.createElement('canvas');
			canvas.width = canvas.height = 256;
			const ctx = canvas.getContext('2d')!;
			ctx.beginPath();
			ctx.arc(128, 128, 128, 0, Math.PI * 2);
			ctx.clip();
			const s = side();
			ctx.drawImage(c.img, c.x - s / 2, c.y - s / 2, s, s, 0, 0, 256, 256);
			pictures.set(id, canvas.toDataURL('image/png'));
			c = undefined;
			show(false);
			saved();
		};
	}
	return { looks, edit, close, menu };
}
