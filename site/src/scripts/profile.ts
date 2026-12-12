import { automaticFace, characters, lookPath, strands, type Look } from './thread';

const colours = ['periwinkle','lavender','plum','pink','coral','apricot','gold','moss','mint','teal','sky','grey'];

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
	const close = () => {
		menu.hidden = true;
		draw.setAttribute('aria-expanded','false');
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
		if (!menu.contains(e.target as Node) && !draw.contains(e.target as Node)) close();
	});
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
		const refresh = () => {
			const saved = looks.get(id);
			const look = saved ?? auto;
			panel.style.setProperty('--tint', `var(--thread-${colour})`);
			get('[data-edit-face]').replaceChildren(face(look,26));
			get('[data-portrait]').replaceChildren(face(look,148,true));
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
			if (choice === 'Automatic') looks.delete(id);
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
	return { looks, edit, close, menu };
}
