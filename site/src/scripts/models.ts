// Sample catalogs for the interactive demo, not the installed programs in Loom.
const providers = [
	{ name: 'Claude', models: ['Opus 5.5', 'Sonnet'], effort: ['Low', 'Medium', 'High', 'Max'] },
	{ name: 'Devin', models: ['Adaptive', 'SWE', 'GPT-6.3 Astra', 'Gemini 4 Neon'], effort: ['Low', 'Medium', 'High'] },
	{ name: 'Codex', models: ['GPT-6.3', 'GPT-6.3 Mini'], effort: ['Medium', 'High'] },
];
type Pick = { brain: typeof providers[number]; model: string; effort: string; mode: string; speed: string };
const start = (brain = providers[0]): Pick => ({ brain, model: brain.models[0], effort: 'Medium', mode: 'Code', speed: 'Standard' });
const label = (pick: Pick) => `${pick.model} · ${pick.effort}`;

function button(text: string, click: () => void, active?: boolean) {
	const b = document.createElement('button');
	b.type = 'button';
	b.textContent = text;
	b.onclick = click;
	if (active !== undefined) b.setAttribute('aria-pressed', String(active));
	return b;
}

export function modelPicker(app: HTMLElement) {
	const get = <T extends HTMLElement = HTMLElement>(selector: string) => app.querySelector<T>(selector)!;
	const menu = get('[data-model-menu]');
	const input = get<HTMLInputElement>('[data-model-menu] input');
	const list = get('[data-model-results]');
	const include = get<HTMLInputElement>('[data-include-chat] input');
	const chats = new Map<string, Pick>();
	const defaults = new Map<string, Pick>();
	let chat = 'Juniper', editing = '', editor = false, scope = '';
	let draft = start(), pick = start();
	const current = (name: string) => chats.get(name) ?? defaults.get(name) ?? start();
	const chip = () => {
		const now = current(chat);
		get('[data-model-name]').textContent = now.brain.name === 'Claude' ? label(now) : `${now.brain.name} · ${now.model}`;
		const icon = app.querySelector<HTMLElement>('.chip.brain .brain-icon');
		if (icon) icon.hidden = now.brain.name !== 'Claude';
	};
	const controls = (node: HTMLElement, choice: Pick, update: (pick: Pick) => void) => {
		node.replaceChildren();
		const track = (title: string, key: 'effort' | 'mode' | 'speed', options: string[]) => {
			const row = document.createElement('div');
			const group = document.createElement('div');
			for (const value of options)
				group.append(button(value, () => update({ ...choice, [key]: value }), choice[key] === value));
			row.append(title, group);
			node.append(row);
		};
		const devin = choice.brain.name === 'Devin';
		const astra = choice.model === 'GPT-6.3 Astra';
		if (devin) track('Session Mode', 'mode', ['Code', 'Smart', 'Ask', 'Plan', 'Bypass Permissions']);
		track('Effort', 'effort', astra ? ['Low', 'Medium', 'High', 'XHigh', 'Max'] : choice.brain.effort);
		if (devin) track('Speed', 'speed', ['Standard', astra ? 'Fast' : 'Ultrafast']);
	};
	const settings = () => {
		get('[data-programs]').replaceChildren(...providers.map(b => button(b.name, () => {
			draft = start(b);
			include.checked = false;
			settings();
		}, b === draft.brain)));
		get('[data-default-model] b').textContent = draft.model;
		get('[data-chat-brain] b').textContent = current(editing).brain.name;
		get('[data-include-chat]').hidden = draft.brain === current(editing).brain;
		controls(get('[data-pane=brain] [data-effort]'), draft, next => { draft = next; settings(); });
	};
	const close = () => { menu.hidden = true; };
	const choose = (next: Pick) => {
		if (editor) { draft = next; settings(); close(); }
		else { pick = next; render(); }
	};
	function render() {
		const terms = input.value.toLowerCase().trim().split(/\s+/).filter(Boolean);
		get('[data-model-menu] header b').textContent = scope || 'This chat';
		get('[data-model-back]').hidden = editor || !scope;
		list.replaceChildren();
		const first = current(chat).brain;
		for (const brain of [first, ...providers.filter(b => b !== first)]) {
			if (scope && scope !== brain.name) continue;
			const rows = terms.length ? brain.models.filter(name =>
				terms.every(t => `${brain.name} ${name}`.toLowerCase().includes(t))) : scope ? brain.models : brain.models.slice(0, 2);
			if (!rows.length) continue;
			const head = document.createElement('header');
			head.textContent = brain.name;
			if (!scope) head.append(button('All models', () => { scope = brain.name; input.value = ''; render(); input.focus(); }));
			list.append(head);
			const base = !editor && defaults.get(chat)?.brain === brain ? defaults.get(chat)! : start(brain);
			if (!terms.length) {
				const reset = button(`Use default · ${label(base)}`, () => choose(base));
				reset.className = 'row-choice';
				list.append(reset);
			}
			for (const model of rows) {
				const row = button(model, () => choose(pick.brain === brain && pick.model === model ? pick : { ...start(brain), model }), pick.brain === brain && model === pick.model);
				row.className = 'row-choice';
				list.append(row);
			}
		}
		if (!list.children.length) list.textContent = 'No matching models';
		controls(get('[data-model-menu] [data-effort]'), pick, choose);
		get('[data-model-menu] footer span').textContent = label(pick);
	}
	function open(inEditor: boolean) {
		editor = inEditor;
		pick = editor ? draft : current(chat);
		scope = editor ? pick.brain.name : '';
		input.value = '';
		menu.toggleAttribute('data-editor', editor);
		get('[data-model-menu] footer').hidden = get('[data-model-menu] [data-effort]').hidden = editor;
		menu.hidden = false;
		render();
		input.focus();
	}
	input.oninput = render;
	get('.chip.brain').onclick = () => open(false);
	get('[data-default-model]').onclick = () => open(true);
	get('[data-model-back]').onclick = () => { scope = ''; render(); };
	get('[data-model-close]').onclick = close;
	get('[data-model-apply]').onclick = () => {
		const base = defaults.get(chat) ?? start();
		if (pick.brain === base.brain && pick.model === base.model && pick.effort === base.effort && pick.mode === base.mode && pick.speed === base.speed)
			chats.delete(chat);
		else chats.set(chat, pick);
		chip();
		close();
	};
	get('[data-save-model]').onclick = () => {
		if (!get('[data-include-chat]').hidden) {
			if (include.checked) chats.delete(editing);
			else chats.set(editing, current(editing));
		}
		defaults.set(editing, draft);
		include.checked = false;
		settings();
		chip();
	};
	document.addEventListener('pointerdown', e => { if (!menu.contains(e.target as Node)) close(); });
	document.addEventListener('keydown', e => {
		if (e.key === 'Escape' && !menu.hidden) { e.stopImmediatePropagation(); e.preventDefault(); close(); }
	}, true);
	chip();
	return {
		chat(name: string) { chat = name; close(); chip(); },
		edit(name: string, provider?: string) {
			editing = name;
			if (!defaults.has(name)) defaults.set(name, start(providers.find(b => b.name === provider)));
			draft = defaults.get(name)!;
			include.checked = false;
			settings();
		},
	};
}
