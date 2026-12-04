// /shop/AUTHOR/NAME on loom.rip: a package's page (docs/weft-spec.md, "The registry"). Its examples are
// drawn by Weft's web renderer from the views the shop drew when the version was uploaded, light or
// dark. Its README is Markdown, written by its author, so what it shows is held to text, links and
// pictures: no HTML of its own.
import { Marked, type Tokens } from 'marked';
import { call, message } from './shop';

// Weft's web renderer: it sets window.weft. Only this page and the admin area load it.
import '../../../design/weft.js';
declare const weft: { render: (view: unknown, root: HTMLElement, opts: { accent?: string; sound?: false }) => void };

type Example = { name: string; view: unknown };

type Pkg = {
	name: string;
	author: string;
	verified: boolean;
	version: string;
	description: string;
	license: string;
	can_do: string[];
	components: string[];
	installs: number;
	readme: string;
	examples: Example[];
	versions: { version: string; created: number }[];
};

function escape(text: string): string {
	return text.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
}

function safe(href: string, pictures = false): boolean {
	if (/^https:\/\//i.test(href)) return true;
	if (pictures) return false;
	return /^(http:\/\/|mailto:|#|\/(?!\/))/i.test(href);
}

const markdown = new Marked({
	gfm: true,
	renderer: {
		html({ text }: Tokens.HTML | Tokens.Tag) {
			return escape(text);
		},
		link(this: { parser: { parseInline: (t: Tokens.Generic[]) => string } }, token: Tokens.Link) {
			const inner = this.parser.parseInline(token.tokens);
			if (!safe(token.href)) return inner;
			return `<a href="${escape(token.href)}" rel="nofollow noopener" target="_blank">${inner}</a>`;
		},
		image(token: Tokens.Image) {
			if (!safe(token.href, true)) return escape(token.text);
			return `<img src="${escape(token.href)}" alt="${escape(token.text)}" loading="lazy" referrerpolicy="no-referrer">`;
		},
	},
});

function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls = '', text = ''): HTMLElementTagNameMap[K] {
	const e = document.createElement(tag);
	if (cls) e.className = cls;
	if (text) e.textContent = text;
	return e;
}

function initials(name: string): string {
	const short = name.split('/').pop() ?? name;
	const parts = short.split('-').filter(Boolean);
	return (parts.length > 1 ? parts[0][0] + parts[1][0] : short.slice(0, 2)).toUpperCase();
}

function day(at: number): string {
	return new Date(at).toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric' });
}

// What an agent is told to do with it.
function prompt(p: Pkg): string {
	return `Install ${p.name} from loom's component shop with install_component, then use its components (${p.components.join(', ')}) in your views. read_component gives their props.`;
}

function fact(box: HTMLElement, label: string, value: HTMLElement | string) {
	box.append(el('span', 'label', label));
	if (typeof value === 'string') box.append(el('span', '', value));
	else box.append(value);
}

// Report, with a reason, to the shop's review queue.
function reporting(box: HTMLElement, p: Pkg) {
	const open = el('button', 'report', 'Report…');
	open.type = 'button';
	open.addEventListener('click', () => {
		const form = el('form', 'report-form');
		const input = el('textarea');
		input.placeholder = "What's wrong with it";
		input.maxLength = 1000;
		input.required = true;
		const send = el('button', 'btn btn-quiet small', 'Send');
		send.type = 'submit';
		const said = el('span', 'said');
		form.append(input, send, said);
		form.addEventListener('submit', async (e) => {
			e.preventDefault();
			send.disabled = true;
			const a = await call('/report', { name: p.name, version: p.version, reason: input.value.trim() });
			send.disabled = false;
			if (a.status === 200) form.replaceChildren(el('span', 'said', 'Reported. Thank you.'));
			else said.textContent = message(a);
		});
		open.replaceWith(form);
		input.focus();
	});
	box.append(open);
}

export async function packagePage(view: HTMLElement, name: string): Promise<string | null> {
	const a = await call(`/packages/${name}`);
	if (a.status !== 200) return message(a);
	const p = a.body as unknown as Pkg;
	const short = p.name.split('/').pop() ?? p.name;
	document.title = `${p.name} · loom`;

	view.querySelector('[data-mark]')!.textContent = initials(p.name);
	view.querySelector('[data-name]')!.textContent = short;
	const author = el('a', '', p.author);
	author.href = `/shop/${p.author}/`;
	const rest = [p.verified ? 'Verified' : '', p.version, p.license].filter(Boolean).join(' · ');
	view.querySelector('[data-by]')!.replaceChildren('by ', author, rest ? ` · ${rest}` : '');
	view.querySelector('[data-description]')!.textContent = p.description;
	view.querySelector<HTMLAnchorElement>('[data-open]')!.href = `loom://shop/${p.name}`;
	const copy = view.querySelector<HTMLButtonElement>('[data-copy]')!;
	const label = copy.querySelector('span')!;
	copy.addEventListener('click', async () => {
		await navigator.clipboard.writeText(prompt(p));
		label.textContent = 'Copied';
		setTimeout(() => (label.textContent = 'Copy prompt'), 2000);
	});

	// The examples, one at a time, light or dark.
	const stage = view.querySelector<HTMLElement>('[data-stage]')!;
	const picks = view.querySelector<HTMLElement>('[data-examples]')!;
	const preview = view.querySelector<HTMLElement>('[data-preview]')!;
	const examples = p.examples.filter((e) => e.view);
	let shown = 0;
	const draw = () => {
		for (const [i, b] of [...picks.children].entries()) b.classList.toggle('on', i === shown);
		if (examples.length) weft.render(examples[shown].view, preview, { sound: false });
		else preview.replaceChildren(el('span', 'quiet', 'Its examples don’t draw.'));
	};
	examples.forEach((e, i) => {
		const b = el('button', '', e.name);
		b.type = 'button';
		b.addEventListener('click', () => {
			shown = i;
			draw();
		});
		picks.append(b);
	});
	picks.hidden = examples.length < 2;
	const dark = document.documentElement.dataset.theme === 'dark' || (!document.documentElement.dataset.theme && matchMedia('(prefers-color-scheme: dark)').matches);
	const schemes = view.querySelector<HTMLElement>('[data-schemes]')!;
	const scheme = (s: string) => {
		stage.dataset.scheme = s;
		for (const b of schemes.querySelectorAll<HTMLElement>('button')) b.classList.toggle('on', b.dataset.pick === s);
		draw();
	};
	for (const b of schemes.querySelectorAll<HTMLElement>('button')) b.addEventListener('click', () => scheme(b.dataset.pick!));
	// Drawn once the page is shown, since Weft lays a view out by the room it has.
	view.addEventListener('shown', () => scheme(dark ? 'dark' : 'light'), { once: true });

	view.querySelector('[data-readme]')!.innerHTML = p.readme.trim() ? (markdown.parse(p.readme) as string) : '';

	const facts = view.querySelector<HTMLElement>('[data-facts]')!;
	const can = el('span', 'lines');
	for (const line of p.can_do.length ? p.can_do : ['Only draws']) can.append(el('span', '', line));
	fact(facts, 'Can do', can);
	const chips = el('span', 'chips');
	for (const c of p.components) chips.append(el('span', 'chip', c));
	fact(facts, 'Components', chips);
	fact(facts, 'Installs', p.installs.toLocaleString());
	const versions = el('span', 'lines');
	p.versions.forEach((v, i) => versions.append(el('span', i ? 'quiet' : '', `${v.version} · ${day(v.created)}`)));
	fact(facts, 'Versions', versions);
	reporting(facts, p);
	return null;
}
