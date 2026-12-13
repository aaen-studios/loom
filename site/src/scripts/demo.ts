// Plays the live copy of the app (src/components/AppDemo.astro) once, as three short scenes,
// each in its own chat: the person's message typed and sent, then the reply written in. Juniper
// answers with an Acta card's pill (app.rs, card_pill); in the Flat group chat the router picks
// who answers, and the line over the reply names it (room_view.rs, route_line), under Biscuit's
// earlier reply with an email it drafted, to send, edit or reject (draft.ts); Moss starts a
// T3 thread, whose card works and then is done with its pull request (t3_view.rs,
// thread_card). After a few seconds' rest the next chat opens from its row in the sidebar, and
// after the last it stays still. A click in it ends every scene where it would end, and each
// chat's row opens it.
//
// What opens by hand is the app's: a card's pill opens its preview under the pointer and its
// side preview on a click (acta_ui.rs, card_side); the ring in the header opens the context card,
// with the plan's limits under it (app.rs, context_ring); the header's pin opens the chat's pins
// (pins_pop); a message's bar puts the person's reactions on it (message_bar), and its Reply and ⋯, or words selected in it, put a reply bar
// over the composer or open its menu (reply_bar, ctx_menu); the paperclip opens its menu (plus_menu,
// plus_sub); a row drags to a new place (droppable); and the sidebar collapses to the rail, as
// it is anyway in a narrow window (rail.rs), or with no room for the rail, as on a phone, opens
// over the chat from the header. The header gives way in a narrow window as the app's does (model/header.rs).
//
// The page plays no sound (LOO-694): not loom's sounds, and not a view's, which Weft draws
// with sound off. The mic is loom's own dictation writing the words into the composer as
// they're said.
//
// The composer's main button is voice mode while the composer is empty in an agent's chat, Send
// once something's typed, and Stop while the agent answers, its icon fading and growing into the
// next (desktop/src/live_ui.rs, composer_main). Voice mode starts live mode, only once it's clicked
// (desktop/src/model/live.rs): its view takes the chat's place, with the agent above the words
// and Text, Mute and End. The talk is scripted: you ask, the agent thinks and
// answers in two sentences, and listens again. End leaves the talk in the chat as messages.
//
// It plays only while it's on screen, and with reduced motion it shows each chat's end instead.
import { draft } from './draft';
import { keysIn } from './keys';
import { modelPicker } from './models';
import { profileLooks } from './profile';
import { automaticFace, characters, lookPath, loopPath, threadOf, threadsIn, tieOf, tiesIn, yarnsIn, type Look, type Mood, type Thread } from './thread';
// Weft's web renderer, as the instance draws views with it: it sets window.weft.
import '../../../design/weft.js';

declare const weft: {
	render: (view: unknown, root: HTMLElement, opts: { accent?: string; reply?: boolean; sound?: false; live?: { act: (command: string) => void }; onPress?: (press: { submit?: boolean }) => void }) => void;
	invalid: (root: HTMLElement, errors: Record<string, string>) => void;
};

/** A live view's badge (protocol.md, "Live views"), as the instance sends it in the view. */
type Live = { id: string; state: 'live' | 'paused' | 'ended'; ends: string; updated: number; count: number; ended?: number; why?: string; updating?: boolean };
/** What a live view's menu has before the view's own items (view_menu.rs, Live::menu), with
 * Lucide's icons as the app draws them. */
const LIVE_MENU: Record<Live['state'], [string, string, string][]> = {
	live: [
		['live.run', 'Update now', '<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/>'],
		['live.renew', 'Renew', '<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/>'],
		['live.pause', 'Pause', '<rect x="14" y="3" width="5" height="18" rx="1"/><rect x="5" y="3" width="5" height="18" rx="1"/>'],
		['live.stop', 'Stop', '<rect width="18" height="18" x="3" y="3" rx="2"/>'],
	],
	paused: [
		['live.resume', 'Resume', '<path d="M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z"/>'],
		['live.renew', 'Renew', '<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/>'],
		['live.stop', 'Stop', '<rect width="18" height="18" x="3" y="3" rx="2"/>'],
	],
	ended: [['live.renew', 'Renew', '<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/>']],
};

type Chat = 'juniper' | 'flat' | 'moss' | `new-${number}`;
type AgentChat = Exclude<Chat, 'flat'>;
/** How full each chat's session is, in thousands of tokens of 200k, what its card's title
 * says, what the chat costs (its last turn's tokens and the last 24 hours') and its line, when
 * it was compacted: in the Flat group chat, the member that answered last's. What fills it, as
 * loom counts each turn: its tools' output in thousands of tokens, and the person's messages
 * that filled it most, each by its words with its tools' output and the rest; none once it's
 * compacted or fresh, until loom counts a turn again. */
type Fill = { used: number; title: string; line: string; turn: string; day: string; who?: string; tools?: number; turns?: [string, number, number][] };
/** The Flat group chat's context once Pip has answered there. */
const PIP_FILL: Fill = {
	used: 18,
	title: "Pip's context",
	line: '',
	turn: '31k',
	day: '240k',
	who: 'Pip',
	tools: 9,
	turns: [['Whose turn is it to buy coffee?', 5, 3]],
};
/** The steps of Moss's T3 thread, a minute apart as its card counts them, before it's done:
 * what it does in plain words, and its call. */
const T3_STEPS: [string, string][] = [
	['Reading how the decks load', 'Read src/decks/load.ts'],
	['Caching the decks on the phone', 'Edit src/decks/cache.ts'],
	['Running the offline tests', 'bun test offline'],
];

/** Live mode's talk in each agent's chat: what you ask, and the two sentences of the answer. */
const LIVE_TALKS: Record<AgentChat, { name: string; color: string; ask: string; reply: string[] }> = {
	juniper: {
		name: 'Juniper',
		color: 'sky',
		ask: "What's on my plate today?",
		reply: ['Two things today.', 'The half marathon sign-up is due at 15:00, and Biscuit is waiting on your OK for the reply to the landlord.'],
	},
	moss: {
		name: 'Moss',
		color: 'mint',
		ask: 'Do the flashcards work offline now?',
		reply: ['They do.', "The decks are cached on the phone, and the pull request's checks pass."],
	},
};
/** How the thread follows its level: rising in 0.08 s and falling in 0.25 s, nearly still while
 * the agent thinks, and taking half the mic's level (desktop/src/model/live.rs, RISE, FALL,
 * THINKING, MIC). */
const LIVE_RISE = 0.08;
const LIVE_FALL = 0.25;
const LIVE_THINKING = 0.03;
const LIVE_MIC = 0.5;
/** A word as it's said: when it starts and ends, in ms into the talk, and each of its syllables'
 * start, length and loudness, which the level follows. */
type Said = { w: string; at: number; end: number; syl: [number, number, number][] };
/** About how many syllables a word has, a number being said as a few. */
const syllables = (w: string) => {
	if (/\d/.test(w)) return Math.min(4, Math.max(2, w.replace(/\D/g, '').length));
	const groups = w.toLowerCase().match(/[aeiouy]+/g)?.length ?? 1;
	return Math.max(1, groups - (/[^aeiou]e$/i.test(w) && w.length > 3 ? 1 : 0));
};
/** Words said one after another from `from` ms, each syllable its own loudness, with a breath
 * after a comma or a full stop; `pace` stretches it. */
function spoken(words: string[], from: number, pace: number): Said[] {
	const out: Said[] = [];
	let t = from;
	for (const w of words) {
		const syl: [number, number, number][] = [];
		const at = t;
		for (let i = 0; i < syllables(w); i++) {
			const dur = (130 + Math.random() * 90) * pace;
			syl.push([t, dur, 0.55 + Math.random() * 0.45]);
			t += dur + 18;
		}
		out.push({ w, at, end: t, syl });
		t += (/[,.?!]$/.test(w) ? 280 : 60 + Math.random() * 50) * pace;
	}
	return out;
}
/** How loud the words are at `e` ms: a swell on each syllable, a dip between them, and nothing
 * between words. */
function levelIn(words: Said[], e: number) {
	for (const s of words) {
		if (e < s.at) break;
		if (e >= s.end) continue;
		for (const [at, dur, peak] of s.syl) {
			if (e >= at && e < at + dur) return peak * Math.pow(Math.sin((Math.PI * (e - at)) / dur), 0.6) * (0.9 + 0.1 * Math.sin(e * 0.15));
		}
		return 0.12;
	}
	return 0;
}

/** Lucide's crossed-out pin, as the app's Unpin has it (Ico::PinOff). */
const UNPIN_ICON =
	'<path d="M12 17v5"></path><path d="M15 9.34V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H7.89"></path><path d="m2 2 20 20"></path><path d="M9 9v1.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h11"></path>';

/** A pause that ends early, with an error, when the demo is stopped. */
class Stopped extends Error {}

/** A reply's words, to write in a word at a time as an agent writes them, with its pieces (a
 * card's pill, a mention, a link) each coming whole where it is. */
function writing(said: HTMLElement) {
	const texts: [Text, string][] = [];
	const pieces: HTMLElement[] = [];
	const steps: (() => void)[] = [];
	const walk = (el: Node) => {
		for (const n of [...el.childNodes]) {
			if (n instanceof Text) {
				const whole = n.data;
				texts.push([n, whole]);
				const words = whole.match(/\s*\S+\s*/g) ?? [whole];
				for (let i = 1; i <= words.length; i++) {
					const upTo = words.slice(0, i).join('');
					steps.push(() => (n.data = upTo));
				}
			} else if (n instanceof HTMLElement && n.matches('.msg-bar, .reacts')) {
				// The message's bar and reactions, which aren't its words.
			} else if (n instanceof HTMLElement && n.matches('.acta-pill, .mention, .link')) {
				pieces.push(n);
				steps.push(() => (n.style.display = ''));
			} else walk(n);
		}
	};
	walk(said);
	return {
		steps,
		clear() {
			for (const [n] of texts) n.data = '';
			for (const p of pieces) p.style.display = 'none';
		},
		all() {
			for (const [n, whole] of texts) n.data = whole;
			for (const p of pieces) p.style.display = '';
		},
	};
}

export function play(app: HTMLElement) {
	let scale = 1;
	// DOM rectangles and pointer events are in viewport pixels, but a positioned
	// child uses the demo's zoomed coordinates.
	const rect = (el: Element | Range) => {
		const r = el.getBoundingClientRect();
		return new DOMRect(r.x / scale, r.y / scale, r.width / scale, r.height / scale);
	};
	threadsIn(app);
	yarnsIn(app);
	const head = threadOf(app.querySelector('svg[data-head]'))!;
	const lists: Record<Chat, HTMLElement> = {
		juniper: app.querySelector<HTMLElement>('.msgs.mine')!,
		flat: app.querySelector<HTMLElement>('.msgs.room')!,
		moss: app.querySelector<HTMLElement>('.msgs.moss')!,
	};
	const tpl = (id: string) => (document.getElementById(id) as HTMLTemplateElement).content.firstElementChild!.cloneNode(true) as HTMLElement;
	const chatOf = (row: HTMLElement): Chat => (row.closest<HTMLElement>('[data-new-chat]')?.dataset.newChat as Chat | undefined)
		?? (row.closest('.msgs.room') ? 'flat' : row.closest('.msgs.moss') ? 'moss' : 'juniper');
	let chat: Chat = 'juniper';

	// An Acta card's preview, which the page's CSS opens under its pill, goes over it when
	// there's no room under it in the chat, as the app keeps a popover in the window.
	for (const pill of app.querySelectorAll<HTMLElement>('.acta-pill')) {
		const preview = pill.querySelector<HTMLElement>('.acta-preview');
		if (!preview) continue;
		const place = () => {
			const at = pill.closest<HTMLElement>('.chat');
			if (!at) return;
			preview.classList.remove('up');
			preview.style.display = 'flex';
			const tall = preview.offsetHeight;
			preview.style.display = '';
			if (pill.getBoundingClientRect().bottom + tall + 8 > at.getBoundingClientRect().bottom) preview.classList.add('up');
		};
		pill.addEventListener('pointerenter', place);
		pill.addEventListener('focus', place);
	}
	// A card's pill, or Open in its preview, opens its side preview beside the chat (docs/integrations.md,
	// "Acta beside the chat"; acta_ui.rs, card_side). Its status chip's menu moves the card, and
	// its pill's dot and preview with it; a tick ticks a subtask, and the counts follow; the tabs
	// show Details, Comments and Activity, and Comment adds what was typed to the comments.
	const actaSide = app.querySelector<HTMLElement>('[data-acta-side]');
	const sidePill = lists.juniper.querySelector<HTMLElement>('.acta-pill[data-card="LIFE-4"]');
	const focusCard = (button: HTMLButtonElement, on: boolean) => {
		button.title = on ? 'Split' : 'Focus';
		button.setAttribute('aria-label', button.title);
		button.querySelector('path')!.setAttribute('d', on
			? 'M20 10h-6V4m0 6 7-7M4 14h6v6m0-6-7 7'
			: 'M14 4h6v6M20 4l-7 7M10 20H4v-6m0 6 7-7');
	};
	if (actaSide && sidePill) {
		const focus = actaSide.querySelector<HTMLButtonElement>('[data-focus]')!;
		const expand = (on: boolean) => {
			actaSide.classList.toggle('focus', on);
			focusCard(focus, on);
		};
		focus.onclick = () => expand(!actaSide.classList.contains('focus'));
		const show = (open: boolean) => {
			if (open && !workspace.hidden) showSpace();
			expand(false);
			actaSide.hidden = !open;
			if (open) sidePill.blur();
		};
		sidePill.querySelector('.acta-face')!.addEventListener('click', () => show(true));
		sidePill.querySelector('[data-acta-open]')?.addEventListener('click', (e) => {
			e.stopPropagation();
			show(true);
		});
		actaSide.querySelector('[data-acta-close]')!.addEventListener('click', () => show(false));
		// ⋯: Follow, and Following with its tick, which stops it; Copy link, Copy branch and
		// Make a thread close it.
		const more = actaSide.querySelector<HTMLButtonElement>('[data-acta-more]')!;
		const moreMenu = actaSide.querySelector<HTMLElement>('[data-acta-more-menu]')!;
		const openMore = (open: boolean) => {
			moreMenu.hidden = !open;
			more.setAttribute('aria-expanded', String(open));
		};
		more.addEventListener('click', () => openMore(moreMenu.hidden === true));
		for (const item of moreMenu.querySelectorAll<HTMLButtonElement>('button')) item.addEventListener('click', () => openMore(false));
		const follow = actaSide.querySelector<HTMLButtonElement>('[data-acta-follow]')!;
		follow.addEventListener('click', () => {
			const on = follow.getAttribute('aria-pressed') !== 'true';
			follow.setAttribute('aria-pressed', String(on));
			follow.querySelector('[data-follow-words]')!.textContent = on ? 'Following' : 'Follow';
		});
		document.addEventListener('pointerdown', (e) => {
			if (!moreMenu.hidden && !more.parentElement!.contains(e.target as Node)) openMore(false);
		});
		// The tabs, and the box to comment in under Comments.
		const reply = actaSide.querySelector<HTMLFormElement>('[data-acta-reply]')!;
		const tabs = [...actaSide.querySelectorAll<HTMLButtonElement>('[data-acta-tab]')];
		for (const tab of tabs) {
			tab.addEventListener('click', () => {
				for (const t of tabs) t.setAttribute('aria-selected', String(t === tab));
				for (const pane of actaSide.querySelectorAll<HTMLElement>('[data-acta-pane]')) pane.hidden = pane.dataset.actaPane !== tab.dataset.actaTab;
				reply.hidden = tab.dataset.actaTab !== 'comments';
			});
		}
		reply.addEventListener('submit', (e) => {
			e.preventDefault();
			const box = reply.querySelector<HTMLTextAreaElement>('[data-acta-reply-words]')!;
			const words = box.value.trim();
			if (!words) return;
			const comment = document.createElement('div');
			comment.className = 'as-comment';
			comment.innerHTML = '<span class="as-avatar">Y</span><div><div class="as-who"><b>You</b> · now</div><p></p></div>';
			comment.querySelector('p')!.textContent = words;
			const list = actaSide.querySelector<HTMLElement>('[data-acta-comments]')!;
			list.append(comment);
			actaSide.querySelector('[data-acta-comment-count]')!.textContent = String(list.children.length);
			box.value = '';
		});
		const chip = actaSide.querySelector<HTMLButtonElement>('[data-acta-status]')!;
		const menu = actaSide.querySelector<HTMLElement>('[data-acta-menu]')!;
		const openMenu = (open: boolean) => {
			menu.hidden = !open;
			chip.setAttribute('aria-expanded', String(open));
		};
		chip.addEventListener('click', () => openMenu(menu.hidden === true));
		for (const item of menu.querySelectorAll<HTMLButtonElement>('[data-status]')) {
			item.addEventListener('click', () => {
				const words = item.dataset.words!;
				for (const at of [chip, sidePill]) at.style.setProperty('--status', item.dataset.color!);
				chip.querySelector('.as-words')!.textContent = words;
				sidePill.querySelector('.cp-status')!.textContent = words;
				for (const other of menu.querySelectorAll('[data-status]')) other.classList.toggle('on', other === item);
				openMenu(false);
			});
		}
		document.addEventListener('pointerdown', (e) => {
			if (!menu.hidden && !chip.parentElement!.contains(e.target as Node)) openMenu(false);
		});
		const ticks = [...actaSide.querySelectorAll<HTMLButtonElement>('[data-tick]')];
		for (const tick of ticks) {
			tick.addEventListener('click', () => {
				const done = tick.classList.toggle('done');
				tick.setAttribute('aria-checked', String(done));
				const n = ticks.filter((t) => t.classList.contains('done')).length;
				const words = `Subtasks ${n} of ${ticks.length}`;
				actaSide.querySelector('[data-acta-count]')!.textContent = `Subtasks · ${n} of ${ticks.length}`;
				const line = sidePill.querySelector<HTMLElement>('.cp-subtasks');
				if (line) {
					line.firstChild!.textContent = words;
					line.querySelector<HTMLElement>('.cp-bar span')!.style.width = `${(100 * n) / ticks.length}%`;
				}
			});
		}
	}
	const typed = app.querySelector<HTMLElement>('.typed')!;
	const starters = app.querySelector<HTMLElement>('[data-starters]')!;
	const greeting = app.querySelector<HTMLElement>('[data-greeting]')!;
	for (const button of starters.querySelectorAll<HTMLButtonElement>('[data-ask]')) {
		button.onclick = () => {
			typed.textContent = button.dataset.ask!;
			typed.focus({preventScroll:true});
			window.getSelection()?.collapse(typed,typed.childNodes.length);
		};
	}

	// The composer's main button (desktop/src/model/live.rs, Main): Stop while the agent answers
	// and nothing's typed, voice mode while nothing's typed in an agent's chat, and Send otherwise,
	// with its name following it.
	const mainBtn = app.querySelector<HTMLButtonElement>('[data-main-btn]')!;
	function drawMain() {
		const empty = (typed.textContent ?? '').trim() === '';
		starters.querySelector<HTMLButtonElement>('[data-panel]')!.hidden = !empty;
		const main = app.classList.contains('busy') && empty ? 'stop' : empty && !app.classList.contains('in-room') ? 'live' : 'send';
		if (mainBtn.dataset.main === main) return;
		mainBtn.dataset.main = main;
		const name = main === 'live' ? 'Start voice mode' : main === 'stop' ? 'Stop' : 'Send';
		mainBtn.setAttribute('aria-label', name);
		mainBtn.title = name;
	}
	new MutationObserver(drawMain).observe(typed, { childList: true, characterData: true, subtree: true });
	new MutationObserver(drawMain).observe(app, { attributes: true, attributeFilter: ['class'] });
	drawMain();

	// How full the open chat's session context is, after its model, in thousands of tokens of
	// its 200k (app.rs, context_ring; model.rs, ContextFill), with the plan's limits under it in
	// its card. Its card shows under the pointer and stays once the ring is clicked, until a
	// click outside, Esc or the ring again (app.rs, context_hover, toggle_context).
	const ringAt = app.querySelector<HTMLElement>('.context-at')!;
	const ring = ringAt.querySelector<HTMLButtonElement>('[data-context]')!;
	const card = ringAt.querySelector<HTMLElement>('[data-context-card]')!;
	const cardLine = card.querySelector<HTMLElement>('[data-context-line]')!;
	let cardKept = false;
	let cardLeft = 0;
	// Each chat's session: Juniper's, the Flat group chat's member that answered last, Biscuit
	// until Pip answers ("Biscuit's context"), and Moss's (model.rs, context_title,
	// ContextFill::costs, ContextFill::line, ContextFill::split, ContextFill::turn_rows).
	const fills: Record<Chat, Fill> = {
		juniper: {
			used: 82,
			title: 'Context',
			line: 'Compacted 2 h ago',
			turn: '410k',
			day: '6.2M',
			tools: 47,
			turns: [
				['How has my 5 km time come along since spring?', 30, 8],
				["What's on my plate today?", 9, 4],
			],
		},
		flat: {
			used: 61,
			title: "Biscuit's context",
			line: '',
			turn: '58k',
			day: '1.2M',
			who: 'Biscuit',
			tools: 38,
			turns: [['Has the landlord written back about the boiler?', 26, 7]],
		},
		moss: {
			used: 24,
			title: 'Context',
			line: 'Compacted 15 h ago',
			turn: '64k',
			day: '380k',
			tools: 15,
			turns: [['The flashcards app breaks on the train. Can you make it work offline?', 12, 4]],
		},
	};
	const turnsAt = card.querySelector<HTMLElement>('[data-context-turns]')!;
	/** A message's row in the open chat, by its words. */
	const rowSaying = (words: string) =>
		[...lists[chat].querySelectorAll<HTMLElement>('.row.you')].find((r) => r.querySelector('.bubble')?.textContent?.trim() === words);
	const drawContext = () => {
		const { used, title, line, turn, day, tools, turns } = fills[chat];
		const size = 200;
		const percent = Math.floor((used * 100) / size);
		ring.querySelector<SVGElement>('.fill')!.style.setProperty('--fill', String(percent));
		// Split once loom counted a turn of it: its tools' output, darker, then the rest.
		const split = tools !== undefined;
		const out = Math.min(tools ?? 0, used);
		card.querySelector<HTMLElement>('.cc-bar')!.classList.toggle('whole', !split);
		card.querySelector<HTMLElement>('[data-context-bar-tools]')!.style.setProperty('--fill', `${(out * 100) / size}%`);
		card.querySelector<HTMLElement>('[data-context-bar]')!.style.setProperty('--fill', split ? `${((used - out) * 100) / size}%` : `${percent}%`);
		for (const row of card.querySelectorAll<HTMLElement>('[data-context-split]')) row.hidden = !split;
		card.querySelector<HTMLElement>('[data-context-tools]')!.textContent = `${out}k`;
		card.querySelector<HTMLElement>('[data-context-rest]')!.textContent = `${used - out}k`;
		// The person's messages that filled it most, biggest first, the biggest filling its
		// row; each goes to its message, lit.
		for (const old of turnsAt.querySelectorAll('.cc-turn')) old.remove();
		const most = Math.max(0, ...(turns ?? []).map(([, t, w]) => t + w));
		turnsAt.hidden = !turns?.length || most === 0;
		for (const [words, t, w] of [...(turns ?? [])].sort((a, b) => b[1] + b[2] - (a[1] + a[2]))) {
			const b = document.createElement('button');
			b.type = 'button';
			b.className = 'cc-turn';
			b.setAttribute('aria-label', `${words}, ${t + w}k`);
			const head = document.createElement('span');
			head.className = 'cc-row';
			const said = document.createElement('span');
			said.textContent = words;
			const n = document.createElement('span');
			n.className = 'cc-tokens';
			n.textContent = `${t + w}k`;
			head.append(said, n);
			const mini = document.createElement('span');
			mini.className = 'cc-mini';
			for (const [kind, part] of [
				['t', t],
				['r', w],
			] as const) {
				const s = document.createElement('span');
				s.className = kind;
				s.style.setProperty('--fill', `${(part * 100) / most}%`);
				mini.append(s);
			}
			b.append(head, mini);
			b.addEventListener('click', () => {
				showCard(false);
				const row = rowSaying(words);
				if (!row || row.classList.contains('unsent')) return;
				row.scrollIntoView({ block: 'center' });
				flash(row);
			});
			turnsAt.append(b);
		}
		card.querySelector<HTMLElement>('[data-context-amount]')!.textContent = `${used}k of ${size}k`;
		card.querySelector<HTMLElement>('.cc-title')!.textContent = title;
		card.setAttribute('aria-label', title);
		cardLine.textContent = line;
		cardLine.hidden = line === '';
		card.querySelector<HTMLElement>('[data-context-turn]')!.textContent = turn;
		card.querySelector<HTMLElement>('[data-context-day]')!.textContent = day;
		ringAt.classList.toggle('warn', percent >= 70 && percent < 90);
		ringAt.classList.toggle('bad', percent >= 90);
		ring.setAttribute('aria-label', `Context ${percent}%, ${used}k of ${size}k`);
	};
	/** Where the card hangs: under the ring, centred on it, and kept 8px inside the window
	 * (app.rs, context_ring, snap_to_window_with_margin). */
	const placeCard = () => {
		const frame = rect(app);
		const at = rect(ring);
		const room = app.clientWidth;
		const width = Math.min(300, room - 16);
		const middle = (at.left + at.right) / 2 - frame.left - app.clientLeft;
		const left = Math.min(Math.max(middle - width / 2, 8), room - 8 - width);
		card.style.setProperty('--card-left', `${left}px`);
		card.style.setProperty('--card-width', `${width}px`);
		card.style.setProperty('--card-top', `${at.bottom - frame.top - app.clientTop + 4}px`);
	};
	const showCard = (open: boolean, kept = false) => {
		if (open) placeCard();
		card.hidden = !open;
		cardKept = open && kept;
		ring.setAttribute('aria-expanded', String(cardKept));
	};
	ringAt.addEventListener('pointerenter', () => {
		cardLeft++;
		if (card.hidden) showCard(true);
	});
	ringAt.addEventListener('pointerleave', () => {
		const left = ++cardLeft;
		setTimeout(() => {
			if (!cardKept && left === cardLeft) showCard(false);
		}, 160);
	});
	ring.addEventListener('click', () => showCard(!cardKept, !cardKept));
	document.addEventListener('pointerdown', (e) => {
		if (cardKept && !ringAt.contains(e.target as Node)) showCard(false);
	});
	// Compact now leaves a tenth, as a compaction does, and loom's line where it happened; a
	// fresh session starts from nothing, with its line where it starts. In the group chat both
	// name the member (model.rs, mark_text).
	for (const b of card.querySelectorAll<HTMLButtonElement>('[data-context-act]')) {
		b.addEventListener('click', () => {
			const compact = b.dataset.contextAct === 'compact';
			const before = fills[chat].used;
			const after = compact ? Math.max(1, Math.round(before / 10)) : 0;
			const who = fills[chat].who;
			// What loom counted of it goes with what it held, until its next turn.
			fills[chat] = { ...fills[chat], used: after, line: compact ? 'Compacted just now' : '', tools: undefined, turns: undefined };
			drawContext();
			const line = tpl('demo-loom-line');
			line.querySelector('span')!.textContent = compact
				? `${who ? `${who}'s context` : 'Context'} compacted · ${before}k → ${after}k`
				: `${who ? `${who}'s fresh session` : 'A fresh session'} starts here`;
			lists[chat].append(line);
			startChat();
			showCard(false);
		});
	}

	// Replying (docs/chat.md, "Replying to a message"): a message's Reply, or words selected in it,
	// put a bar over the composer's words (app.rs, reply_bar).
	const replyBar = app.querySelector<HTMLElement>('[data-reply-bar]')!;
	/** A message's words, on one line: an agent's answer, or what the person wrote, with an
	 *  Acta card's pill as its id, as it was written (docs/chat.md, "Cards in messages"). */
	const wordsOf = (row: HTMLElement) => {
		const said = row.querySelector('.said, .bubble')?.cloneNode(true) as HTMLElement | undefined;
		for (const extra of said?.querySelectorAll(':scope > .msg-bar, :scope > .reacts') ?? []) extra.remove();
		for (const pill of said?.querySelectorAll<HTMLElement>('.acta-pill') ?? []) pill.replaceWith(pill.dataset.card ?? '');
		return said?.textContent?.replace(/\s+/g, ' ').trim() ?? '';
	};
	/** Who said a message: its agent's name over it, or in a group chat the line's, or "You". */
	const whoOf = (row: HTMLElement) =>
		row.classList.contains('reply') ? (row.querySelector('.who, .routed-who')?.textContent?.trim() ?? 'Juniper') : 'You';
	/** Replies to a message in the open chat; one in a chat that isn't open is left be. */
	const replyTo = (row: HTMLElement, part?: string, ask = false) => {
		if (chatOf(row) !== chat) return;
		const who = whoOf(row);
		const words = (part ?? wordsOf(row)).replace(/\s+/g, ' ').trim();
		replyBar.querySelector('.rb-head')!.textContent =
			ask && part ? `Asking ${who} about` : row.classList.contains('reply') ? `Replying to ${who}` : 'Replying to yourself';
		replyBar.querySelector('.rb-words')!.textContent = words;
		replyBar.hidden = false;
	};
	const unreply = () => (replyBar.hidden = true);
	app.querySelector('[data-reply-x]')!.addEventListener('click', unreply);
	/** A message lit for a moment, as Jump in the pins leaves it. */
	const flash = (row: HTMLElement) => {
		row.classList.add('lit');
		setTimeout(() => row.classList.remove('lit'), 1800);
	};
	// Words selected in a message have a small bar over them: centred above the selection, or
	// below it when there's no room above, inside the chat (app.rs, picked_ui::bar_at).
	let picked: HTMLElement | null = null;
	const unpick = () => {
		picked?.remove();
		picked = null;
	};
	const chatPane = app.querySelector<HTMLElement>('.chat')!;
	chatPane.addEventListener('mouseup', () => {
		setTimeout(() => {
			unpick();
			const sel = getSelection();
			const words = (sel?.toString() ?? '').replace(/\s+/g, ' ').trim();
			const row = sel?.anchorNode?.parentElement?.closest<HTMLElement>('.row[data-msg]');
			if (!words || !row || !row.contains(sel!.focusNode)) return;
			picked = tpl('demo-picked');
			if (!row.classList.contains('reply')) picked.querySelector('[data-pick="ask"]')!.remove();
			app.append(picked);
			const at = rect(app);
			const column = rect(chatPane);
			const r = rect(sel!.getRangeAt(0));
			const [w, h, gap] = [picked.offsetWidth, picked.offsetHeight, 8];
			const left = column.left + gap;
			const x = Math.min(Math.max(r.left + r.width / 2 - w / 2, left), Math.max(column.right - gap - w, left));
			const [top, bottom] = [column.top + gap, Math.max(column.bottom - gap - h, column.top + gap)];
			const [above, below] = [r.top - gap - h, r.bottom + gap];
			const y = above >= top ? above : below <= bottom ? below : top;
			picked.style.left = `${x - at.left}px`;
			picked.style.top = `${y - at.top}px`;
			for (const b of picked.querySelectorAll<HTMLButtonElement>('[data-pick]')) {
				b.addEventListener('click', () => {
					if (b.dataset.pick === 'copy') navigator.clipboard?.writeText(words).catch(() => {});
					else replyTo(row, words, b.dataset.pick === 'ask');
					sel?.removeAllRanges();
					unpick();
				});
			}
		});
	});
	document.addEventListener('pointerdown', (e) => {
		if (picked && !picked.contains(e.target as Node)) unpick();
	});
	// Reactions (docs/chat.md, "Reactions"; app.rs, reaction_marks): on the bubble's bottom-left
	// edge, each emoji once, with no count or name. A click on one, or on an emoji in the
	// message's bar or menu, puts the person's own on or takes it off; one an agent put there
	// too stays when the person's goes. The bar's 👍 ❤️ 😂 show which are the person's.
	/** Puts the person's `emoji` on a message, or takes it off. */
	const react = (row: HTMLElement, emoji: string, on: boolean) => {
		const bubble = row.querySelector<HTMLElement>('.said, .bubble');
		if (!bubble) return;
		let marks = bubble.querySelector<HTMLElement>(':scope > .reacts');
		let mark = [...(marks?.children ?? [])].find((m) => (m as HTMLElement).dataset.emoji === emoji) as HTMLElement | undefined;
		if (on && !mark) {
			if (!marks) {
				marks = document.createElement('span');
				marks.className = 'reacts';
				bubble.append(marks);
			}
			const made = document.createElement('button');
			made.type = 'button';
			made.className = 'react';
			made.dataset.emoji = emoji;
			made.setAttribute('aria-label', emoji);
			made.addEventListener('click', () => react(row, emoji, !('mine' in made.dataset)));
			marks.append(made);
			mark = made;
		}
		if (mark) {
			mark.toggleAttribute('data-mine', on);
			if (!on && !mark.dataset.by) mark.remove();
		}
		if (marks && !marks.children.length) marks.remove();
	};
	/** The person's own reactions on a message. */
	const mineOf = (row: HTMLElement) => new Set([...row.querySelectorAll<HTMLElement>('.reacts > .react[data-mine]')].map((m) => m.dataset.emoji!));
	/** Both senders use one toolbar. The demo toggles eyes where the app opens the picker. */
	const reactsOf = (row: HTMLElement) => {
		const bar = tpl('demo-message-bar');
		bar.querySelector('.reply-btn')!.addEventListener('click', () => replyTo(row));
		bar.dataset.time = row.dataset.when?.split(' ').at(-1) ?? '';
		bar.querySelector('[data-copy-reply]')!.addEventListener('click', () => {
			navigator.clipboard?.writeText(wordsOf(row)).catch(() => {});
		});
		bar.querySelector('[data-pin-reply]')!.addEventListener('click', () => pin(row, !pinned.has(row)));
		row.append(bar);
		row.querySelector('.msg-bar .bar-pick')?.addEventListener('click', () => react(row, '👀', !mineOf(row).has('👀')));
		for (const m of row.querySelectorAll<HTMLElement>('.reacts > .react')) {
			m.addEventListener('click', () => react(row, m.dataset.emoji!, !('mine' in m.dataset)));
		}
	};
	app.querySelectorAll<HTMLElement>('.msgs .row[data-msg]').forEach(reactsOf);
	// A message's ⋯ on its bar opens its menu under the bar, the bar kept and ⋯ lit while it's
	// open: what the bar doesn't have, Copy, Pin or Unpin, Branch from here, Make a card… and,
	// after a line, Delete, which goes at once and leaves a quiet mark where it was (docs/chat.md,
	// "Deleting a message"; app.rs, ctx_menu, deleted_mark). A right click on a view in it opens
	// the whole menu: the view's own items, Copy as picture, Save as picture… and Save as app…, then a
	// line (view_menu.rs), and a live view's controls before those, then a line. Branch from
	// here, Make a card… and the view's picture and app items only close it here.
	let menu: HTMLElement | null = null;
	let barRow: HTMLElement | null = null;
	const unmenu = () => {
		menu?.remove();
		menu = null;
		barRow?.classList.remove('menu-open');
		barRow?.querySelector('.msg-bar .more-btn')?.setAttribute('aria-expanded', 'false');
		barRow = null;
	};
	const remove = (row: HTMLElement) => {
		const mark = tpl('demo-gone');
		mark.querySelector('.gone-words')!.textContent = row.classList.contains('reply') ? `${whoOf(row)}'s message was deleted` : 'You deleted a message';
		row.classList.add('deleted');
		row.append(mark);
		// Deleting a message takes its pin.
		if (pinned.delete(row)) drawPins();
	};
	const msgMenu = (row: HTMLElement, e: MouseEvent, view: HTMLElement | null, more: HTMLElement | null = null) => {
		unmenu();
		menu = tpl('demo-more');
		// From the bar's ⋯: neither the reactions nor Reply, which the bar has.
		if (more) {
			const strip = menu.querySelector('.menu-reacts')!;
			strip.nextElementSibling!.remove();
			strip.remove();
			menu.querySelector('[data-act="reply"]')!.remove();
		}
		if (view) menu.prepend(...tpl('demo-view-items').children);
		const live = view && lives.get(view);
		if (live) {
			const items = LIVE_MENU[live.state].map(([act, title, icon]) => {
				const b = document.createElement('button');
				b.type = 'button';
				b.setAttribute('role', 'menuitem');
				b.dataset.act = act;
				b.innerHTML = `<svg class="i" viewBox="0 0 24 24">${icon}</svg>${title}`;
				return b;
			});
			const line = document.createElement('div');
			line.className = 'menu-line';
			line.setAttribute('role', 'separator');
			menu.prepend(...items, line);
		}
		// Its quick reactions before Delete, each the person's own on or off, and the smiley,
		// which puts 👀 on or off here (app.rs, react_strip). A pick shuts the menu.
		const strip = menu.querySelector<HTMLElement>('.menu-reacts');
		if (strip) {
			menu.querySelector('[data-act="delete"]')!.before(strip, strip.nextElementSibling!);
			const mine = mineOf(row);
			for (const b of strip.querySelectorAll<HTMLButtonElement>('[data-react]')) {
				b.classList.toggle('on', mine.has(b.dataset.react!));
				b.addEventListener('click', () => {
					react(row, b.dataset.react!, !mine.has(b.dataset.react!));
					unmenu();
				});
			}
			strip.querySelector('[data-react-pick]')!.addEventListener('click', () => {
				react(row, '👀', !mine.has('👀'));
				unmenu();
			});
		}
		const at = rect(app);
		let top = e.clientY / scale - at.top + 6;
		if (more) {
			// Its right end under the bar's, a little below it.
			const bar = rect(more.closest('.msg-bar')!);
			menu.style.left = `${Math.max(8, bar.right - at.left - 245)}px`;
			top = bar.bottom - at.top + 4;
			barRow = row;
			row.classList.add('menu-open');
			more.setAttribute('aria-expanded', 'true');
		} else menu.style.left = `${Math.max(8, Math.min(e.clientX / scale - at.left, at.width - 253))}px`;
		menu.style.top = `${top}px`;
		// Pin, or Unpin with its crossed-out pin while it's pinned.
		if (pinned.has(row)) {
			const item = menu.querySelector('[data-act="pin"]')!;
			item.querySelector('span')!.textContent = 'Unpin';
			item.querySelector('svg')!.innerHTML = UNPIN_ICON;
		}
		for (const item of menu.querySelectorAll<HTMLButtonElement>('[data-act]')) {
			item.addEventListener('click', () => {
				if (item.dataset.act === 'reply') replyTo(row);
				else if (item.dataset.act === 'copy') navigator.clipboard?.writeText(wordsOf(row)).catch(() => {});
				else if (item.dataset.act === 'pin') pin(row, !pinned.has(row));
				else if (item.dataset.act === 'delete') remove(row);
				else if (view && item.dataset.act?.startsWith('live.')) liveAct(view, item.dataset.act);
				unmenu();
			});
		}
		app.append(menu);
		// Kept inside the window, as the app's menus are.
		const low = at.height - menu.offsetHeight - 8;
		if (top > low) menu.style.top = `${Math.max(8, low)}px`;
	};
	// A second press shuts it.
	const moreOf = (b: HTMLElement) =>
		b.addEventListener('click', (e) => {
			if (b.getAttribute('aria-expanded') === 'true') unmenu();
			else msgMenu(b.closest<HTMLElement>('.row')!, e, null, b);
		});
	app.querySelectorAll<HTMLElement>('.msgs .more-btn').forEach(moreOf);
	app.addEventListener('contextmenu', (e) => {
		const target = e.target as Element;
		const row = target.closest<HTMLElement>('.msgs .row[data-msg]:not(.deleted)');
		if (!row || target.closest('input, textarea, [contenteditable], a')) return;
		e.preventDefault();
		msgMenu(row, e, target.closest<HTMLElement>('.placed-view'));
	});
	document.addEventListener('pointerdown', (e) => {
		const on = e.target as Element;
		if (menu && !menu.contains(on) && !on.closest?.('.more-btn')) unmenu();
	});
	// The header in a narrow window gives way as the app's does (desktop/src/model/header.rs),
	// before it reaches the window's buttons: one step at a time, always in this order, until
	// nothing in it runs past its end. Then the name shortens to about three letters, then the
	// mode's words, and then the rest of the name (model::header::fit). Its words cut to
	// nothing, the mode's chip goes, and the name gets back what that gives. Narrower than the
	// app's window ever gets, as on a phone, the thread beside the name goes too, before the
	// name gives any more. What it took from each shows whole under the pointer
	// (model::header::Fit::cut). Widths are measured to the fraction of a pixel, so a name or
	// words that fit are never cut.
	const header = app.querySelector<HTMLElement>('[data-header]')!;
	const steps = ['fit-members', 'fit-close', 'fit-chevrons'];
	/** How far past its end the header may run and still fit: a rounding error, not a pixel. */
	const SLACK = 0.01;
	/** The least of its name a shortened head keeps while the mode's words can still give
	 * (model::header::NAME_LEAST). */
	const NAME_LEAST = 48;
	const wordsIn = (el: Element | null) => el?.textContent?.replace(/\s+/g, ' ').trim() ?? '';
	const shortened = (el: Element | null) => !!el && el.scrollWidth > el.clientWidth;
	/** How wide `el`'s words are, to the fraction of a pixel. */
	const widthOf = (el: HTMLElement) => {
		const r = document.createRange();
		r.selectNodeContents(el);
		return rect(r).width;
	};
	/** At most `most` of words `whole` wide, or all of them when that's room enough. */
	const cap = (el: HTMLElement, whole: number, most: number) => {
		el.style.maxWidth = most >= whole ? '' : `${most}px`;
	};
	const tipIf = (el: HTMLElement, cut: boolean, words: string) => {
		if (cut) el.title = words;
		else el.removeAttribute('title');
	};
	const fitHeader = () => {
		const headBtn = header.querySelector<HTMLElement>(app.classList.contains('in-room') ? '.room-btn' : '.agent-btn')!;
		const name = headBtn.querySelector<HTMLElement>('.head-name')!;
		header.classList.remove(...steps, 'fit-mode', 'fit-thread');
		for (const el of header.querySelectorAll<HTMLElement>('.head-name, .mode-words')) el.style.maxWidth = '';
		// How far the chips run past the header's end, inside its padding.
		const over = () => {
			const end = rect(header).right - parseFloat(getComputedStyle(header).paddingRight);
			return rect(header.lastElementChild!).right - end;
		};
		for (const step of steps) {
			if (over() <= SLACK) break;
			header.classList.add(step);
		}
		if (over() > SLACK) {
			const whole = widthOf(name);
			// The name down to its least, or whole once it fits.
			const shorten = () => {
				name.style.maxWidth = '';
				const most = Math.max(whole - over(), Math.min(whole, NAME_LEAST));
				cap(name, whole, most);
				return most;
			};
			let most = shorten();
			if (over() > SLACK) {
				header.classList.add('fit-thread');
				most = shorten();
			}
			if (over() > SLACK) cap(name, whole, Math.max(most - over(), 0));
		}
		const count = headBtn.querySelector('.room-count');
		const cut = shortened(name) || (!!count && header.classList.contains('fit-members'));
		tipIf(headBtn, cut, count ? `${wordsIn(name)} · ${wordsIn(count)}` : wordsIn(name));
	};
	new ResizeObserver(fitHeader).observe(header);
	document.fonts.ready.then(fitHeader);
	// And once the sidebar has finished sliding, at the width it ends at.
	const side = app.querySelector<HTMLElement>('.side')!;
	side.addEventListener('transitionend', (e) => {
		if (e.target === side) fitHeader();
	});

	// Each chat opens from its row in the chat's place, as the app's does (room_view.rs,
	// open_room): Juniper's, the Flat group chat and Moss's. Each has its own head, pins and
	// session, and leaving one closes what's open over it.
	const headName = header.querySelector<HTMLElement>('.agent-btn .head-name')!;
	const profiles = new Map<string, {name: string; role: string; instructions: string}>();
	const displayName = (id: string) => profiles.get(id)?.name ?? id;
	const created = new Map<string, string>();
	const chatFor = (name: string): AgentChat | undefined => {
		if (name === 'Juniper') return 'juniper';
		if (name === 'Moss') return 'moss';
		if (created.has(name)) return name as AgentChat;
	};
	const activeAgent = () => chat === 'flat' ? 'Juniper' : LIVE_TALKS[chat].name;
	const showLook = (look: Look, color: string) => {
		head.tint(color);
		head.character(look);
		app.style.setProperty('--tint', `var(--thread-${color})`);
		greeting.querySelector('path')!.setAttribute('d',lookPath(look,true));
	};
	const startChat = () => {
		const empty = chat.startsWith('new-') && !lists[chat].childElementCount;
		app.classList.toggle('starting',empty);
		greeting.hidden = starters.hidden = !empty;
		phName.parentElement!.replaceChildren(empty ? 'Ask ' : 'Reply to ', phName, empty ? ' anything' : '');
	};
	const sendDraft = () => {
		const text = typed.textContent?.trim();
		if (!chat.startsWith('new-') || !text) return;
		const row = tpl('demo-live-you');
		row.querySelector('.bubble')!.textContent = text;
		lists[chat].append(row);
		typed.replaceChildren();
		startChat();
		wire(row);
		send(row);
	};
	mainBtn.addEventListener('click',sendDraft);
	typed.onkeydown = e => {
		if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); sendDraft(); }
	};
	const workspace = app.querySelector<HTMLElement>('[data-workspace]')!;
	const spaceFocus = workspace.querySelector<HTMLButtonElement>('[data-space-focus]')!;
	const handoff = workspace.querySelector<HTMLButtonElement>('[data-handoff]')!;
	const spaces = new Map<Chat, string>();
	const browserButton = app.querySelector<HTMLButtonElement>('[data-browser]')!;
	const expandSpace = (on: boolean) => {
		workspace.classList.toggle('focus',on);
		focusCard(spaceFocus,on);
	};
	const showSpace = (item?: string, switchingTabs = false) => {
		if (!switchingTabs) expandSpace(false);
		workspace.hidden = !item;
		browserButton.lastChild!.textContent = item === 'Browser' ? 'Hide browser' : 'Open browser';
		if (!item) {
			spaces.delete(chat);
			arrangeDraft();
			return;
		}
		spaces.set(chat, item);
		if (actaSide && !actaSide.hidden) actaSide.querySelector<HTMLButtonElement>('[data-acta-close]')!.click();
		for (const el of workspace.querySelectorAll<HTMLElement>('[data-space]')) el.hidden = el.dataset.space !== item;
		const tracker = item === 'Tracker';
		workspace.querySelector<HTMLElement>('[data-app-name]')!.hidden = !tracker;
		workspace.querySelector<HTMLElement>('[data-remote-tabs]')!.hidden = tracker;
		workspace.querySelector<HTMLElement>('.space-foot')!.hidden = tracker;
		for (const tab of workspace.querySelectorAll<HTMLButtonElement>('[data-remote]')) {
			tab.setAttribute('aria-pressed',String(tab.dataset.remote === item));
		}
		const who = displayName(activeAgent());
		const status = workspace.querySelector<HTMLElement>('[data-space-status]')!;
		const browser = item === 'Browser';
		const control = (mine: boolean) => {
			status.textContent = mine ? 'You have control' : browser ? `${who} is browsing` : `${who}'s computer`;
			handoff.textContent = mine ? browser ? 'Hand back' : 'Give back' : browser ? 'Take over' : 'Take control';
			handoff.onclick = () => control(!mine);
		};
		control(false);
	};
	for (const tab of workspace.querySelectorAll<HTMLButtonElement>('[data-remote]')) tab.onclick = () => {
		if (tab.dataset.remote !== spaces.get(chat)) showSpace(tab.dataset.remote, true);
	};
	spaceFocus.onclick = () => expandSpace(!workspace.classList.contains('focus'));
	workspace.querySelector<HTMLButtonElement>('[data-space-close]')!.onclick = () => showSpace();
	const toggleRemote = (item: 'Browser' | 'Computer') => showSpace(spaces.get(chat) === item ? undefined : item);
	browserButton.onclick = () => toggleRemote('Browser');
	app.querySelector<HTMLButtonElement>('[data-computer]')!.onclick = () => toggleRemote('Computer');
	const phName = app.querySelector<HTMLElement>('[data-ph-name]')!;
	const drafts = new Map<Chat, string>();
	const mail = app.querySelector<HTMLElement>('.msgs.room .draft')!;
	const desk = app.querySelector<HTMLElement>('[data-draft-desk]')!;
	const splitDraft = app.querySelector<HTMLButtonElement>('[data-split-draft]')!;
	const draftLink = app.querySelector<HTMLButtonElement>('[data-open-draft]')!;
	const focusDraft = desk.querySelector<HTMLButtonElement>('[data-draft-focus]')!;
	const subject = mail.querySelector<HTMLElement>('[data-field="subject"]')!;
	const draftOpen = mail.querySelector<HTMLElement>('.draft-open')!;
	let inline = true;
	const focusDesk = (on: boolean) => {
		desk.classList.toggle('focus', on);
		focusCard(focusDraft, on);
	};
	// Move the editor itself. Draft fields and pending Undo still belong to the same card.
	const arrangeDraft = () => {
		const wide = workspace.hidden && app.clientWidth >= 841 && app.clientHeight >= 481 && chat === 'flat' && !draftOpen.hidden;
		const split = wide && !inline;
		desk.hidden = !split;
		splitDraft.hidden = !wide || split;
		draftLink.hidden = !split;
		draftLink.textContent = subject.textContent || 'Draft email';
		if (!split) focusDesk(false);
		if (split !== desk.contains(mail)) {
			if (split) desk.querySelector('[data-draft-body]')!.append(mail);
			else draftLink.after(mail);
		}
	};
	splitDraft.onclick = draftLink.onclick = () => {
		inline = false;
		arrangeDraft();
		desk.querySelector('[data-draft-body]')!.scrollTop = 0;
	};
	focusDraft.onclick = () => focusDesk(!desk.classList.contains('focus'));
	desk.querySelector<HTMLButtonElement>('[data-inline-draft]')!.onclick = () => {
		inline = true;
		arrangeDraft();
		splitDraft.scrollIntoView({block:'nearest'});
	};
	new ResizeObserver(arrangeDraft).observe(app);
	new MutationObserver(arrangeDraft).observe(draftOpen, {attributes:true,attributeFilter:['hidden']});
	subject.addEventListener('input',arrangeDraft);
	const details = app.querySelector<HTMLElement>('[data-details]')!;
	const pill = app.querySelector<HTMLButtonElement>('[data-agent-details]')!;
	const models = modelPicker(app);
	const permission = app.querySelector<HTMLSelectElement>('.mode select')!;
	const preferences = new Map<Chat, number>();
	const slide = (el: HTMLElement, from: string, duration = 230) => {
		if (matchMedia('(prefers-reduced-motion: reduce)').matches) return;
		el.animate([{ translate: from, opacity: 0 }, { translate: '0 0', opacity: 1 }],
			{ duration, easing: 'cubic-bezier(.2,.7,.3,1)' });
	};
	const hideDetails = () => {
		details.hidden = true;
		pill.setAttribute('aria-expanded','false');
	};
	const placeUnderPill = (list: HTMLElement) => {
		const box = rect(app), pos = rect(pill);
		const y = pos.bottom - box.top + 6;
		list.style.maxHeight = `${box.height - y - 8}px`;
		list.style.left = `${Math.max(6, Math.min(pos.left - box.left + (pos.width - list.offsetWidth) / 2, box.width - list.offsetWidth - 6))}px`;
		list.style.top = `${y}px`;
	};
	pill.onclick = () => {
		if (!details.hidden) return hideDetails();
		details.hidden = false;
		placeUnderPill(details);
		pill.setAttribute('aria-expanded','true');
	};
	document.addEventListener('pointerdown', e => {
		if (!pill.contains(e.target as Node) && !details.contains(e.target as Node)) hideDetails();
	});
	details.addEventListener('click',hideDetails);
	details.querySelector<HTMLButtonElement>('[data-show-pins]')!.onclick = () => showPins(true);
	const openChat = (to: Chat) => {
		if (to === chat) return;
		// Live mode ends as another chat opens, its talk left in its own.
		endLive();
		if (actaSide && !actaSide.hidden) actaSide.querySelector<HTMLButtonElement>('[data-acta-close]')!.click();
		if (!pop.hidden) showPins(false);
		showCard(false);
		openPlus(false);
		unreply();
		if (!recording.hidden) mic?.click();
		drafts.set(chat, typed.textContent ?? '');
		typed.textContent = drafts.get(to) ?? '';
		preferences.set(chat, permission.selectedIndex);
		if (chat.startsWith('new-')) lists[chat].hidden = true;
		chat = to;
		const createdChat = chat.startsWith('new-');
		app.classList.toggle('in-new',createdChat);
		if (createdChat) lists[chat].hidden = false;
		typed.contentEditable = createdChat ? 'plaintext-only' : 'false';
		startChat();
		for (const row of app.querySelectorAll<HTMLElement>('[data-agent^="new-"]')) {
			if (row.dataset.agent === chat) row.setAttribute('aria-current','true');
			else row.removeAttribute('aria-current');
		}
		showSpace(spaces.get(chat));
		chatPane.scrollTop = 0;
		slide(chatPane, '0 9px', 180);
		permission.selectedIndex = preferences.get(chat) ?? 0;
		models.chat(activeAgent());
		hideDetails();
		arrangeDraft();
		app.classList.toggle('in-room', to === 'flat');
		app.classList.toggle('in-moss', to === 'moss');
		if (to === 'moss') {
			if (spool) tiesIn(spool);
			setTimeout(() => connectSpool(false), 1200);
		}
		const name = activeAgent();
		const row = app.querySelector<SVGSVGElement>(`.side [data-agent="${name}"] svg[data-loop]`)!;
		headName.textContent = phName.textContent = greeting.querySelector('b')!.textContent = displayName(name);
		showLook(looks.get(name) ?? row.dataset.loop!,row.dataset.color!);
		drawPins();
		drawContext();
		fitHeader();
	};
	// The mic: loom's own dictation (docs/voice.md, "Voice"), on Deepgram Nova-3, which streams. A click
	// starts it, and the words come into the composer as they're said, each coming into focus
	// (LOO-445), the last ones still faint until the engine keeps them and then turning to ink;
	// another click stops it, and the words stay, all kept. With reduced motion they come all at once, with no blur or rise.
	const mic = app.querySelector<HTMLElement>('[data-mic]');
	const recording = app.querySelector<HTMLElement>('.recording')!;
	const pause = recording.querySelector<HTMLButtonElement>('[data-pause]')!;
	let timer = 0;
	let seconds = 0;
	recording.querySelector<HTMLButtonElement>('[data-keep]')!.onclick = () => mic?.click();
	pause.onclick = () => {
		pause.textContent = recording.classList.toggle('paused') ? 'Resume' : 'Pause';
	};
	const HEARD = "Remind me to stretch after tonight's run";
	let dictation = 0;
	/** What this dictation has put in, a span a word, and the space before the first. */
	let heard: HTMLElement | null = null;
	recording.querySelector<HTMLButtonElement>('[data-discard]')!.onclick = () => {
		heard?.remove();
		mic?.click();
	};
	let lead = '';
	const keepAll = () => {
		heard?.querySelectorAll('.heard').forEach((w) => w.classList.remove('hearing'));
		heard = null;
	};
	/** The words said so far, the last `faint` of them still being heard. */
	const hear = (said: string[], faint: number) => {
		if (!heard) return;
		const sure = Math.max(0, said.length - faint);
		for (let i = heard.children.length; i < said.length; i++) {
			const w = document.createElement('span');
			w.className = 'heard hearing';
			w.textContent = (i ? ' ' : lead) + said[i];
			heard.append(w);
		}
		[...heard.children].forEach((w, i) => w.classList.toggle('hearing', i >= sure));
	};
	mic?.addEventListener('click', () => {
		const on = !mic.classList.contains('on');
		mic.classList.toggle('on', on);
		mic.setAttribute('aria-pressed', String(on));
		const id = ++dictation;
		clearInterval(timer);
		recording.hidden = !on;
		if (!on) return keepAll();
		recording.classList.remove('paused');
		pause.textContent = 'Pause';
		seconds = 0;
		const time = recording.querySelector('time')!;
		time.textContent = '0:00';
		timer = window.setInterval(() => {
			if (recording.classList.contains('paused')) return;
			seconds++;
			time.textContent = `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;
		}, 1000);
		const words = HEARD.split(' ');
		const before = typed.textContent ?? '';
		lead = before && !/\s$/.test(before) ? ' ' : '';
		heard = document.createElement('span');
		if (matchMedia('(prefers-reduced-motion: reduce)').matches) {
			typed.append(heard);
			hear(words, 0);
			return;
		}
		void (async () => {
			for (let i = 1; i <= words.length; i++) {
				await new Promise((done) => setTimeout(done, i === 1 ? 300 : 170 + Math.random() * 90));
				while (id === dictation && recording.classList.contains('paused')) await new Promise((done) => setTimeout(done, 150));
				if (id !== dictation || !heard) return;
				if (i === 1) typed.append(heard);
				hear(words.slice(0, i), 2);
			}
			await new Promise((done) => setTimeout(done, 500));
			if (id !== dictation) return;
			hear(words, 0);
		})();
	});
	app.querySelector('[data-room="Flat"]')?.addEventListener('click', () => openChat('flat'));
	app.querySelector('.agent[data-agent="Moss"]')?.addEventListener('click', () => openChat('moss'));
	app.querySelector('.agent[data-agent="Juniper"]')?.addEventListener('click', () => openChat('juniper'));

	// Moss's earlier reply: Spools' card for the T3 loom found (app.rs, spool_connect_card). Sign in, pressed
	// a moment after Moss's chat first opens or by the visitor, connects it: Connecting…, then the
	// tie pulls taut in ink and it says Connected · 12 tools, with Change…. Its tie is made once
	// Moss's chat shows, so it's measured at the width it has there.
	const spool = app.querySelector<HTMLElement>('[data-spool-card]');
	const spoolState = spool?.querySelector<HTMLElement>('[data-spool-state]');
	const spoolBtn = spool?.querySelector<HTMLButtonElement>('[data-spool-btn]');
	let spoolGone = false;
	const spoolConnected = () => {
		if (!spoolState || !spoolBtn) return;
		// Not drawn yet when Moss's chat hasn't been open: it starts taut once it is.
		const svg = spool?.querySelector('svg[data-tie]') ?? null;
		const tie = tieOf(svg);
		if (tie) tie.pull();
		else svg?.setAttribute('data-taut', '');
		// The chip gives way to the address, and the computers that T3 reaches show.
		spool?.querySelector<HTMLElement>('[data-spool-pick]')?.setAttribute('hidden', '');
		spool?.querySelector<HTMLElement>('[data-spool-addr]')?.removeAttribute('hidden');
		spool?.querySelector<HTMLElement>('[data-spool-reach]')?.removeAttribute('hidden');
		spoolState.textContent = 'Connected · 12 tools';
		spoolState.classList.add('on');
		spoolBtn.textContent = 'Change…';
		spoolBtn.classList.remove('primary');
		spoolBtn.hidden = false;
	};
	const connectSpool = (now: boolean) => {
		if (spoolGone || !spoolState || !spoolBtn) return;
		spoolGone = true;
		if (now) return spoolConnected();
		spoolState.textContent = 'Connecting…';
		spoolBtn.hidden = true;
		setTimeout(spoolConnected, 900);
	};
	spoolBtn?.addEventListener('click', () => connectSpool(false));

	// Moss's follow-up command is separate from permission to use the PC.
	const command = lists.moss.querySelector<HTMLElement>('[data-command-approval]')!;
	const result = lists.moss.querySelector<HTMLElement>('[data-command-result]')!;
	const moreWays = command.querySelector<HTMLButtonElement>('[data-allow-more]')!;
	const always = command.querySelector<HTMLButtonElement>('[data-command-answer="Always allowed"]')!;
	const ways = (show: boolean) => {
		always.hidden = !show;
		moreWays.setAttribute('aria-expanded', String(show));
	};
	moreWays.onclick = () => ways(Boolean(always.hidden));
	document.addEventListener('pointerdown', e => {
		if (!always.hidden && !(e.target as Element).closest('.allow-split')) ways(false);
	});
	for (const choice of command.querySelectorAll<HTMLButtonElement>('[data-command-answer]')) {
		choice.onclick = () => {
			ways(false);
			command.hidden = true;
			result.textContent = `${choice.dataset.commandAnswer} · ${command.querySelector('code')!.textContent}`;
			result.hidden = false;
		};
	}

	// Loom's access card in Moss's reply, which its fourth step's call waits on (protocol.md,
	// "Access on a card"). Allow, pressed a moment after it comes or by the visitor, lets the call
	// go on; it and Ask each time leave one quiet line, and Not now leaves its own and refuses the
	// call (app.rs, card_done).
	const access = app.querySelector<HTMLElement>('[data-access-card]');
	const ANSWERS: Record<string, [string, boolean]> = {
		allow: ['Allowed', true],
		ask: ['Asks each time', true],
		not_now: ['Not now', false],
	};
	/** The scene waiting on the card, told when it's answered. */
	let accessAnswered: (() => void) | null = null;
	const answerAccess = (answer: string) => {
		const said = ANSWERS[answer];
		if (!access || !said || access.dataset.answered) return;
		const [how, yes] = said;
		access.dataset.answered = answer;
		access.classList.toggle('no', !yes);
		access.querySelector<HTMLElement>('.access-open')!.hidden = true;
		access.querySelector<HTMLElement>('.access-line')!.hidden = false;
		access.querySelector('[data-access-how]')!.textContent = how;
		// Not now refuses the call, so its step didn't run.
		if (!yes) {
			access.closest('.body')!.querySelector('[data-asks] .step-did')!.textContent = 'Skipped the offline check on Desk PC';
			for (const ok of access.closest('.body')?.querySelectorAll<HTMLElement>('.step[data-asks] .step-ok') ?? []) {
				ok.textContent = '✕';
				ok.classList.add('failed');
			}
		}
		accessAnswered?.();
	};
	access?.addEventListener('click', (e) => {
		const b = (e.target as Element).closest<HTMLElement>('[data-answer]');
		if (b) answerAccess(b.dataset.answer ?? '');
	});

	// The chat's pins (docs/chat.md, "Pinned messages"): the header's pin opens them in a popover under
	// it, the newest first, each drawn as the chat draws its message under who said it and when,
	// cut at about four lines with Show more. Jump goes to the message and lights it, Copy copies
	// it, and Unpin takes it off with Undo for a few seconds (app.rs, pins_pop, pin_row).
	const pinsBtn = app.querySelector<HTMLButtonElement>('[data-pins]')!;
	const pop = app.querySelector<HTMLElement>('[data-pins-pop]')!;
	const pinList = pop.querySelector<HTMLElement>('[data-pins-list]')!;
	const pinEmpty = pop.querySelector<HTMLElement>('.pp-empty')!;
	const pinNote = pop.querySelector<HTMLElement>('[data-pins-note]')!;
	// Every message that can be pinned, and when each was: Juniper's two to start with, the
	// lower the newer, and each one pinned since newer still.
	const pinRows = [...app.querySelectorAll<HTMLElement>('.msgs .row')].filter((r) => r.querySelector(':scope > .pin-btn'));
	const pinAt = new Map<HTMLElement, number>();
	for (const r of pinRows) if (r.dataset.pin) pinAt.set(r, Number(r.dataset.pin));
	const pinned = new Set(pinAt.keys());
	let newest = 0;
	let unpinned: HTMLElement | null = null;
	let noteTimer = 0;
	let lit: HTMLElement | null = null;
	/** One pin: the message's bubble, its words cut at about four lines (app.rs, pin_cut). */
	const pinOf = (row: HTMLElement) => {
		const pin = tpl('demo-pin');
		const who = pin.querySelector('.pin-who')!;
		who.querySelector('b')!.textContent = whoOf(row);
		who.querySelector('time')!.textContent = row.dataset.when ?? '';
		if (row.classList.contains('reply')) {
			const mark = row.querySelector<SVGElement>('.reply-thread')!.cloneNode(true) as SVGElement;
			mark.removeAttribute('class');
			who.prepend(mark);
			pin.style.setProperty('--from', `var(--thread-${mark.dataset.color ?? 'sky'})`);
		}
		const bubble = row.querySelector('.said, .bubble')!.cloneNode(true) as HTMLElement;
		// A pin is the message's words, without its reactions or its bar.
		for (const extra of bubble.querySelectorAll(':scope > .reacts, :scope > .msg-bar')) extra.remove();
		const clip = document.createElement('div');
		clip.style.overflow = 'hidden';
		clip.append(...bubble.childNodes);
		bubble.append(clip);
		pin.querySelector('.pin-msg')!.append(bubble);
		const more = pin.querySelector<HTMLButtonElement>('.pin-more')!;
		const cut = (open: boolean) => {
			clip.style.maxHeight = open ? '' : '6.2em';
			const long = open || clip.scrollHeight > clip.clientHeight + 1;
			clip.style.maskImage = long && !open ? 'linear-gradient(#000 45%, transparent)' : '';
			more.hidden = !long;
			more.textContent = open ? 'Show less' : 'Show more';
		};
		more.addEventListener('click', () => cut(!!clip.style.maxHeight));
		pin.querySelector('[data-act="jump"]')!.addEventListener('click', () => {
			showPins(false);
			flash(row);
		});
		pin.querySelector('[data-act="copy"]')!.addEventListener('click', () => {
			navigator.clipboard?.writeText(wordsOf(row)).catch(() => {});
			note('Copied', 1600);
		});
		pin.querySelector('[data-act="unpin"]')!.addEventListener('click', () => {
			pinned.delete(row);
			unpinned = row;
			drawPins();
			note('Unpinned', 6000, true);
		});
		pin.addEventListener('mouseenter', () => light(null));
		return { pin, cut };
	};
	/** The popover's list, with how many there are on it and on the header's pin, and each
	 * message's own pin by its corner, there while it's pinned. A message not sent yet has none. */
	const drawPins = () => {
		for (const r of pinRows) {
			const on = pinned.has(r);
			r.classList.toggle('pinned', on);
			const action = r.querySelector<HTMLButtonElement>('[data-pin-reply]');
			if (action) {
				action.title = on ? 'Unpin' : 'Pin';
				action.setAttribute('aria-label', action.title);
				action.querySelector('svg')!.innerHTML = on ? UNPIN_ICON : r.querySelector('.pin-btn svg')!.innerHTML;
			}
		}
		const shown = pinRows
			.filter((r) => pinned.has(r) && chatOf(r) === chat && !r.classList.contains('unsent'))
			.sort((a, b) => pinAt.get(a)! - pinAt.get(b)!);
		const drawn = shown.map(pinOf);
		pinList.replaceChildren(...drawn.map((d) => d.pin));
		pinList.hidden = shown.length === 0;
		pinEmpty.hidden = shown.length > 0;
		for (const c of app.querySelectorAll('[data-pins-count]')) c.textContent = shown.length ? String(shown.length) : '';
		// The header has the pin while the chat has some, or while they're open (app.rs, header).
		const at = pinsBtn.closest<HTMLElement>('.pins-at')!;
		const had = at.hidden;
		at.hidden = shown.length === 0 && pop.hidden;
		if (had !== at.hidden) fitHeader();
		if (!pop.hidden) for (const d of drawn) d.cut(false);
	};
	const note = (words: string, ms: number, undo = false) => {
		clearTimeout(noteTimer);
		pinNote.textContent = words;
		pinNote.classList.toggle('copied', !undo);
		if (undo) {
			const b = document.createElement('button');
			b.type = 'button';
			b.textContent = 'Undo';
			b.addEventListener('click', () => {
				if (unpinned) pinned.add(unpinned);
				unpinned = null;
				pinNote.hidden = true;
				drawPins();
			});
			pinNote.append(b);
		}
		pinNote.hidden = false;
		noteTimer = window.setTimeout(() => {
			pinNote.hidden = true;
			unpinned = null;
		}, ms);
	};
	/** The arrow keys' ring, on a pin or none. */
	const light = (pin: HTMLElement | null) => {
		lit?.classList.remove('lit');
		lit = pin;
		lit?.classList.add('lit');
		lit?.scrollIntoView({ block: 'nearest' });
	};
	/** Where the popover goes across the window, as the app works it out (model::pop_under):
	 * centred under the pin, 12px inside the window's edges and no wider than the window less
	 * those, with its nub on the pin but clear of its rounded corners. */
	const placePins = () => {
		const frame = rect(app);
		const pin = rect(pinsBtn);
		const room = app.clientWidth;
		const margin = 12;
		const inset = 12 + 11 / Math.SQRT2;
		const middle = (pin.left + pin.right) / 2 - frame.left - app.clientLeft;
		const width = Math.max(0, Math.min(460, room - 2 * margin));
		const left = Math.min(Math.max(middle - width / 2, margin), Math.max(margin, room - margin - width));
		const nub = width > 2 * inset ? Math.min(Math.max(middle - left, inset), width - inset) : width / 2;
		const at = pop.parentElement!.style;
		at.setProperty('--pop-left', `${left}px`);
		at.setProperty('--pop-width', `${width}px`);
		at.setProperty('--nub-in', `${nub}px`);
		at.setProperty('--nub-at', `${left + nub}px`);
	};
	addEventListener('resize', () => {
		if (!pop.hidden) placePins();
	});
	const showPins = (open: boolean) => {
		pop.hidden = !open;
		if (open) {
			drawPins();
			placePins();
		}
		pinsBtn.setAttribute('aria-expanded', String(open));
		lit = null;
		if (open) {
			pinList.scrollTop = 0;
			pop.classList.remove('scrolled');
			pinList.focus({ preventScroll: true });
		} else {
			pinNote.hidden = true;
			unpinned = null;
			drawPins();
		}
	};
	/** Pins a message, newest of all, or takes its pin off, from its menu or, pinned, its corner. */
	const pin = (row: HTMLElement, on: boolean) => {
		if (on) {
			pinned.add(row);
			pinAt.set(row, --newest);
		} else pinned.delete(row);
		drawPins();
	};
	for (const row of pinRows) {
		row.querySelector(':scope > .pin-btn')!.addEventListener('click', () => pin(row, false));
	}
	/** A message come into a chat since the page was made, as live mode leaves its talk: its pin
	 * while it's pinned, and its bar with the reactions, Reply and ⋯, as every other message has. */
	const wire = (row: HTMLElement) => {
		pinRows.push(row);
		reactsOf(row);
		row.querySelector(':scope > .pin-btn')?.addEventListener('click', () => pin(row, false));
		const more = row.querySelector<HTMLElement>('.msg-bar .more-btn');
		if (more) moreOf(more);
	};
	drawPins();
	pinsBtn.addEventListener('click', () => showPins(pop.hidden === true));
	pinList.addEventListener('scroll', () => pop.classList.toggle('scrolled', pinList.scrollTop > 0));
	document.addEventListener('pointerdown', (e) => {
		if (!pop.hidden && !pop.parentElement!.contains(e.target as Node)) showPins(false);
	});
	document.addEventListener('keydown', (e) => {
		const key = e.key.toLowerCase();
		if (key === 'p' && e.shiftKey && (e.ctrlKey || e.metaKey) && app.matches(':hover, :focus-within')) {
			e.preventDefault();
			showPins(pop.hidden === true);
			return;
		}
		if (pop.hidden) return;
		const pins = [...pinList.children] as HTMLElement[];
		const at = lit ? pins.indexOf(lit) : -1;
		if (e.key === 'ArrowDown' && pins.length) light(pins[Math.min(at + 1, pins.length - 1)]);
		else if (e.key === 'ArrowUp' && pins.length) light(pins[at < 0 ? pins.length - 1 : Math.max(at - 1, 0)]);
		else if (e.key === 'Enter' && lit) (lit.querySelector('[data-act="jump"]') as HTMLButtonElement).click();
		else return;
		e.preventDefault();
	});
	// The composer's + opens its menu over the composer (app.rs, plus_menu): the row under the
	// pointer lit in a breath of the agent's colour, and a row with › opening its list beside
	// it, to its right, or its left where the window has no room (plus_sub). A row is taken
	// with a click, which shuts the menu; Esc, a click outside or the + again shuts it too.
	const composer = app.querySelector<HTMLElement>('.composer')!;
	const plusBtn = app.querySelector<HTMLButtonElement>('[data-plus-btn]')!;
	const plus = app.querySelector<HTMLElement>('[data-plus]')!;
	const subs = [...app.querySelectorAll<HTMLElement>('[data-plus-sub]')];
	const lightRow = (row: Element | null, among: Element) => {
		for (const r of among.querySelectorAll('.plus-row')) r.classList.toggle('lit', r === row);
	};
	/** Where the list beside the menu goes: beside its row, growing up from the row's foot,
	 * or down from its head where there's no room above, kept inside the window. */
	const placeSub = (sub: HTMLElement, row: HTMLElement) => {
		const box = rect(composer);
		const frame = rect(app);
		const at = rect(row);
		const menu = rect(plus);
		const w = sub.offsetWidth;
		const h = sub.offsetHeight;
		let left = at.right + 4;
		if (left + w > frame.right - 8) left = menu.left - 4 - w;
		if (left < frame.left + 8) left = frame.right - 8 - w;
		let top = at.bottom + 5 - h;
		if (top < frame.top + 8) top = at.top;
		sub.style.setProperty('--sub-left', `${left - box.left}px`);
		sub.style.setProperty('--sub-top', `${top - box.top}px`);
	};
	const openSub = (which: string | null) => {
		for (const sub of subs) {
			const on = sub.dataset.plusSub === which;
			if (on === !sub.hidden) continue;
			sub.hidden = !on;
			if (on) {
				lightRow(null, sub);
				placeSub(sub, plus.querySelector<HTMLElement>(`[data-opens="${which}"]`)!);
			}
		}
	};
	function openPlus(open: boolean) {
		plus.hidden = !open;
		plusBtn.setAttribute('aria-expanded', String(open));
		if (open) lightRow(plus.querySelector('.plus-row'), plus);
		openSub(null);
	}
	// On a Mac its keys are ⌘'s.
	if (document.documentElement.dataset.os === 'mac') {
		for (const k of plus.querySelectorAll<HTMLElement>('[data-keys]')) k.textContent = `⌘${k.dataset.keys}`;
	}
	plusBtn.addEventListener('click', () => openPlus(plus.hidden === true));
	for (const row of plus.querySelectorAll<HTMLElement>('.plus-row')) {
		row.addEventListener('pointerenter', () => {
			lightRow(row, plus);
			openSub(row.dataset.opens ?? null);
		});
		row.addEventListener('click', () => {
			if (row.dataset.opens) openSub(row.dataset.opens);
			else openPlus(false);
		});
	}
	for (const sub of subs) {
		for (const row of sub.querySelectorAll<HTMLElement>('.plus-row')) {
			row.addEventListener('pointerenter', () => lightRow(row, sub));
			row.addEventListener('click', () => openPlus(false));
		}
	}
	document.addEventListener('pointerdown', (e) => {
		const on = e.target as Node;
		if (!plus.hidden && !plus.contains(on) && !plusBtn.contains(on) && !subs.some((s) => s.contains(on))) openPlus(false);
	});

	// A row says what its agent is on under its name; a pinned agent's tile, under the pointer.
	const preview = (agent: string, text: string, mood: Mood) => {
		const row = app.querySelector<HTMLElement>(`[data-agent="${agent}"]`);
		const p = row?.querySelector<HTMLElement>('.agent-preview');
		if (p) p.textContent = text;
		if (row?.classList.contains('tile')) row.title = text ? `${displayName(agent)} · ${text}` : displayName(agent);
		threadOf(row?.querySelector('svg[data-thread]') ?? null)?.set(mood);
	};
	// While it's on nothing, a row says its chat's newest message on one line instead: the
	// agent's words as they are, the person's after "You: " (app.rs, agent_row; model.rs, said).
	// It keeps up as each chat goes, a reply's words as they're written.
	const newestIn = (list: HTMLElement) => {
		const row = [...list.querySelectorAll<HTMLElement>(':scope > [data-msg]:not(.unsent)')].filter((r) => !r.hidden).at(-1);
		const words = row ? wordsOf(row) : '';
		return !row || !words ? '' : row.classList.contains('reply') ? words : `You: ${words}`;
	};
	const sayNewest = () => {
		for (const [to, list] of Object.entries(lists)) {
			if (to === 'flat') continue;
			const agent = to === 'juniper' ? 'Juniper' : to === 'moss' ? 'Moss' : to;
			const said = app.querySelector<HTMLElement>(`.side .agent[data-agent="${agent}"] .agent-said`);
			if (said) said.textContent = newestIn(list);
		}
	};
	let saying = 0;
	new MutationObserver(() => {
		if (!saying) saying = requestAnimationFrame(() => { saying = 0; sayNewest(); });
	}).observe(chatPane, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ['class', 'hidden'] });
	sayNewest();

	// A row drags to a new place in the list, or into the folder over its name, as in the app
	// (app.rs, droppable): it fades where it was, and a line in the accent shows where it lands.
	// The folder drags by its name, lifting whole with its rows, to anywhere among the rows out
	// of it (app.rs, folder_head).
	const sideList = app.querySelector<HTMLElement>('.side .list')!;
	const folderHead = sideList.querySelector<HTMLElement>(':scope > .group-head.folder')!;
	const folderBlock = () => [folderHead, ...sideList.querySelectorAll<HTMLElement>(':scope > .agent[data-folder]')];
	let dragged: HTMLElement | null = null;
	let target: { el: HTMLElement; where: 'before' | 'after' | 'in' } | null = null;
	const untarget = () => {
		target?.el.classList.remove('drop-before', 'drop-after', 'drop-in');
		target = null;
	};
	for (const row of [...sideList.querySelectorAll<HTMLElement>(':scope > .agent'), folderHead]) {
		row.draggable = true;
		row.addEventListener('dragstart', (e) => {
			dragged = row;
			const lifted = row === folderHead ? folderBlock() : [row];
			const ghost = document.createElement('div');
			ghost.className = 'ghost';
			// The page's styles are scoped to its markup: the ghost takes the row's scope.
			for (const a of row.attributes) if (a.name.startsWith('data-astro-cid')) ghost.setAttribute(a.name, '');
			ghost.style.width = `${row.offsetWidth}px`;
			for (const el of lifted) ghost.append(el.cloneNode(true));
			app.append(ghost);
			e.dataTransfer?.setDragImage(ghost, 24, 16);
			e.dataTransfer?.setData('text/plain', '');
			if (e.dataTransfer) e.dataTransfer.effectAllowed = 'move';
			setTimeout(() => {
				ghost.remove();
				for (const el of lifted) el.classList.add('dragging');
			});
		});
		row.addEventListener('dragend', () => {
			for (const el of sideList.querySelectorAll('.dragging')) el.classList.remove('dragging');
			dragged = null;
			untarget();
		});
	}
	sideList.addEventListener('dragover', (e) => {
		if (!dragged) return;
		const over = (e.target as Element).closest<HTMLElement>('.list > .agent, .list > .group-head.folder');
		const folder = dragged === folderHead;
		// The folder goes beside a row out of it, never in itself.
		if (!over || over === dragged || (folder && folderBlock().includes(over))) return untarget();
		e.preventDefault();
		const box = over.getBoundingClientRect();
		const where = over === folderHead ? 'in' : e.clientY < box.top + box.height / 2 ? 'before' : 'after';
		if (target?.el === over && target.where === where) return;
		untarget();
		target = { el: over, where };
		over.classList.add(`drop-${where}`);
	});
	sideList.addEventListener('dragleave', (e) => {
		if (!sideList.contains(e.relatedTarget as Node | null)) untarget();
	});
	sideList.addEventListener('drop', (e) => {
		if (!dragged || !target) return;
		e.preventDefault();
		const { el, where } = target;
		const moved = dragged === folderHead ? folderBlock() : [dragged];
		if (where === 'in') folderBlock().filter((x) => x !== dragged).at(-1)!.after(dragged);
		else if (where === 'before') el.before(...moved);
		else el.after(...moved);
		// A row in the folder now, last in it or beside one in it, is in it; beside one out of
		// it, it's out.
		if (dragged !== folderHead) dragged.toggleAttribute('data-folder', where === 'in' || el.hasAttribute('data-folder'));
		untarget();
	});

	// The sidebar: a rail to start with, as the app's is, and a rail anyway in a narrow window.
	// The rail's edge opens it, as Ctrl+B does (app.rs, rail_edge), and the open sidebar's edge
	// drags it wider or narrower, past halfway from its least width to the rail collapsing it,
	// to open again as wide as it was (bar_edge, bar_dragger). In a narrow window it opens over
	// the chat, and with no room for the rail, as on a phone, the header's control opens it
	// there; a row that opens a chat, the shade over the chat or Esc closes it again.
	const headBar = app.querySelector<HTMLButtonElement>('[data-head-bar]')!;
	const railEdge = app.querySelector<HTMLButtonElement>('[data-rail-edge]')!;
	const barEdge = app.querySelector<HTMLElement>('[data-bar-edge]')!;
	const narrow = matchMedia('(max-width: 1189px)');
	const phone = matchMedia('(max-width: 560px)');
	let collapsed = true;
	let overChat = false;
	const rail = () => {
		const railed = !overChat && (collapsed || narrow.matches);
		app.classList.toggle('railed', railed);
	};
	const drawer = (on: boolean) => {
		overChat = on && narrow.matches;
		app.classList.toggle('drawer', overChat);
		headBar.setAttribute('aria-expanded', String(overChat));
		rail();
	};
	/** Ctrl+B: the rail opens, the open sidebar collapses (rail.rs, Sidebar::toggle). */
	const toggleBar = () => {
		if (overChat) return drawer(false);
		collapsed = !app.classList.contains('railed');
		if (!collapsed && narrow.matches) return drawer(true);
		rail();
	};
	headBar.addEventListener('click', () => drawer(true));
	app.querySelector('[data-shade]')!.addEventListener('click', () => drawer(false));
	for (const row of app.querySelectorAll('[data-room="Flat"], .agent[data-agent="Juniper"], .agent[data-agent="Moss"]')) {
		row.addEventListener('click', () => drawer(false));
	}
	phone.addEventListener('change', () => drawer(false));
	railEdge.addEventListener('click', toggleBar);
	// Its least and most (rail.rs, BAR_LEAST, BAR_MOST), the chat keeping 420 (CHAT_LEAST).
	const BAR_LEAST = 200;
	const RAIL = parseFloat(getComputedStyle(app).getPropertyValue('--layout-rail')) || 96;
	barEdge.addEventListener('dblclick', () => app.style.removeProperty('--side-w'));
	barEdge.addEventListener('pointerdown', (e) => {
		if (e.button !== 0) return;
		e.preventDefault();
		const from = e.clientX;
		const start = side.getBoundingClientRect().width / scale;
		const most = Math.max(BAR_LEAST, Math.min(420, app.getBoundingClientRect().width / scale - 420));
		barEdge.setPointerCapture(e.pointerId);
		app.classList.add('resizing');
		const move = (m: PointerEvent) => {
			const to = start + (m.clientX - from) / scale;
			if (to < (BAR_LEAST + RAIL) / 2) {
				done();
				app.style.setProperty('--side-w', `${start}px`);
				collapsed = true;
				rail();
				return;
			}
			app.style.setProperty('--side-w', `${Math.min(most, Math.max(BAR_LEAST, to))}px`);
		};
		const done = () => {
			app.classList.remove('resizing');
			barEdge.removeEventListener('pointermove', move);
			barEdge.removeEventListener('pointerup', done);
			barEdge.removeEventListener('pointercancel', done);
		};
		barEdge.addEventListener('pointermove', move);
		barEdge.addEventListener('pointerup', done);
		barEdge.addEventListener('pointercancel', done);
	});
	// What the rail's edge and search say under the pointer, with the keys this computer has.
	if (document.documentElement.dataset.os === 'mac') {
		railEdge.title = 'Open sidebar  ⌘B';
		app.querySelector<HTMLElement>('[data-side-search]')!.title = 'Search  ⌘K';
	}
	narrow.addEventListener('change', () => drawer(false));
	rail();

	const panel = app.querySelector<HTMLElement>('[data-folio]')!;
	const settingsNav = panel.querySelector<HTMLElement>('.settings-nav')!;
	let lastSetting = 'main';
	const search = panel.querySelector<HTMLInputElement>('[data-settings-search]')!;
	const filterSettings = () => {
		const query = search.value.trim().toLowerCase();
		let found = false;
		settingsNav.querySelector('.settings-pages')!.classList.toggle('filtering', !!query);
		for (const tile of settingsNav.querySelectorAll<HTMLElement>('[data-find]')) {
			const words = `${tile.textContent} ${tile.dataset.find}`.toLowerCase();
			tile.hidden = !query.split(/\s+/).every(word => words.includes(word));
			if (!tile.hidden) found = true;
		}
		panel.querySelector<HTMLElement>('[data-no-settings]')!.hidden = found;
	};
	search.oninput = filterSettings;
	const sizes = {ui: 100, text: 16};
	const renderSizes = () => {
		scale = sizes.ui / 100;
		app.style.setProperty('--ui-scale', String(scale));
		app.style.setProperty('--size-reply', `${sizes.text}px`);
		for (const id of ['ui', 'text'] as const) {
			for (const value of panel.querySelectorAll<HTMLOutputElement>(`[data-value="${id}"]`)) {
				value.value = `${sizes[id]}${id==='ui'?'%':' px'}`;
			}
			for (const btn of panel.querySelectorAll<HTMLButtonElement>(`[data-size="${id}"]`)) {
				const next = sizes[id] + Number(btn.dataset.step) * (id==='ui'?5:1);
				btn.disabled = id==='ui' ? next < 80 || next > 150 : next < 12 || next > 24;
				btn.onclick = () => {
					sizes[id] = next;
					renderSizes();
				};
			}
		}
		fitHeader();
	};
	renderSizes();
	const notifications = panel.querySelector<HTMLInputElement>('[data-notifications]')!;
	notifications.onchange = () => {
		panel.querySelector('[data-notify]')!.textContent = notifications.checked ? 'Notifications on' : 'Notifications off';
	};
	const profile = profileLooks(panel);
	const { looks } = profile;
	const quiet = panel.querySelector<HTMLButtonElement>('[data-quiet]')!;
	const mark = quiet.querySelector('path')!;
	mark.setAttribute('d', loopPath('Pip', 0, false, true));
	quiet.onclick = () => {
		const sleep = quiet.getAttribute('aria-pressed') !== 'true';
		quiet.setAttribute('aria-pressed', String(sleep));
		mark.setAttribute('d', loopPath('Pip', sleep ? -0.8 : 0, sleep, true));
	};
	const updateTheme = () => {
		for (const b of panel.querySelectorAll<HTMLButtonElement>('[data-look]')) {
			b.setAttribute('aria-pressed', String(b.dataset.look === (document.documentElement.dataset.theme ?? 'system')));
		}
	};
	const nav = panel.querySelector<HTMLElement>('.edit-nav')!;
	const more = nav.querySelector<HTMLSelectElement>('[data-edit-more]')!;
	const compactPage = nav.querySelector<HTMLSelectElement>('[data-edit-page]')!;
	const tabs = [...nav.querySelectorAll<HTMLButtonElement>('[data-tab]')];
	const pages = [...tabs.map(b => b.dataset.tab!), ...Array.from(more.options).slice(1).map(o => o.value)];
	const fields = [...panel.querySelectorAll<HTMLInputElement | HTMLSelectElement>('[data-field]')];
	const editorValues = new Map<string, Map<string, string>>();
	let editing = '';
	const values = () => editorValues.get(editing)!;
	// The roster can edit an agent other than the one in the open chat.
	const syncComposer = () => {
		const target = chatFor(editing);
		if (!target) return;
		const mode = Number(values().get('approval'));
		if (target === chat) {
			permission.selectedIndex = mode;
		} else {
			preferences.set(target, mode);
		}
	};
	const machine = panel.querySelector<HTMLElement>('[data-machine-body]')!;
	const removeComputer = panel.querySelector<HTMLButtonElement>('[data-remove-machine]')!;
	const fieldValue = (field: HTMLInputElement | HTMLSelectElement) =>
		field instanceof HTMLInputElement ? String(field.checked) : field.value;
	const refreshEditor = () => {
		const prefs = values();
		for (const field of fields) {
			const value = prefs.get(field.dataset.field!)!;
			if (field instanceof HTMLInputElement) field.checked = value === 'true';
			else field.value = value;
		}
		machine.hidden = prefs.get('computer') !== 'true';
		removeComputer.textContent = 'Remove';
		for (const b of panel.querySelectorAll<HTMLButtonElement>('[data-approval]'))
			b.setAttribute('aria-pressed', String(b.dataset.approval === prefs.get('approval')));
		for (const b of panel.querySelectorAll<HTMLButtonElement>('[data-busy]'))
			b.setAttribute('aria-pressed', String(b.dataset.busy === prefs.get('busy')));
		panel.querySelector<HTMLElement>('[data-workers]')!.hidden = prefs.get('busy') !== '2';
	};
	for (const field of fields) field.onchange = () => {
		values().set(field.dataset.field!, fieldValue(field));
		refreshEditor();
	};
	for (const b of panel.querySelectorAll<HTMLButtonElement>('[data-busy], [data-approval]')) {
		b.onclick = () => {
			if (b.dataset.busy) values().set('busy', b.dataset.busy);
			if (b.dataset.approval) {
				values().set('approval', b.dataset.approval);
				syncComposer();
			}
			refreshEditor();
		};
	}
	panel.querySelector<HTMLButtonElement>('[data-reset-machine]')!.onclick = () => {
		values().set('system', 'Debian');
		machine.querySelector('details')!.open = false;
		refreshEditor();
	};
	removeComputer.onclick = () => {
		if (removeComputer.textContent === 'Remove') {
			removeComputer.textContent = 'Click again to remove';
			return;
		}
		values().set('computer','false');
		machine.querySelector('details')!.open = false;
		refreshEditor();
	};
	const defaults = new Map(fields.map(f => [f.dataset.field!, fieldValue(f)]));
	// Scene ids stay fixed even when two profiles have the same display name.
	const editName = panel.querySelector<HTMLInputElement>('[data-edit-name]')!;
	const editRole = panel.querySelector<HTMLInputElement>('[data-edit-role]')!;
	const editInstructions = panel.querySelector<HTMLTextAreaElement>('[data-edit-instructions]')!;
	const profileActions = panel.querySelector<HTMLElement>('.profile-actions')!;
	const saveProfile = panel.querySelector<HTMLButtonElement>('[data-profile-save]')!;
	const profileDrafts = new Map<string, {name: string; role: string; instructions: string}>();
	const changeProfile = () => {
		const saved = profiles.get(editing)!;
		const draft = {name: editName.value, role: editRole.value, instructions: editInstructions.value};
		const changed = draft.name !== saved.name || draft.role !== saved.role || draft.instructions !== saved.instructions;
		if (changed) profileDrafts.set(editing, draft);
		else profileDrafts.delete(editing);
		profileActions.hidden = !changed;
		saveProfile.disabled = !draft.name.trim();
	};
	for (const input of [editName, editRole, editInstructions]) input.oninput = changeProfile;
	panel.querySelector<HTMLButtonElement>('[data-profile-cancel]')!.onclick = () => {
		profileDrafts.delete(editing);
		panel.hidden = true;
	};
	saveProfile.onclick = () => {
		const draft = profileDrafts.get(editing);
		if (!draft?.name.trim()) return;
		const name = draft.name.trim();
		const role = draft.role.trim();
		profiles.set(editing, {name, role, instructions: draft.instructions});
		if (editing === 'Moss') command.querySelector('[data-command-question]')!.textContent = `Let ${name} run this command?`;
		profileDrafts.delete(editing);
		const row = sideList.querySelector<HTMLElement>(`[data-agent="${editing}"]`)!;
		row.dataset.for = role;
		row.dataset.displayName = name;
		const label = row.querySelector('.agent-name') ?? row.querySelector('.tile-name, .agent-text')!;
		label.textContent = name;
		if (row.classList.contains('tile')) row.title = name;
		const roster = panel.querySelector<HTMLButtonElement>(`[data-profile="${editing}"]`)!;
		roster.title = name;
		roster.setAttribute('aria-label', name);
		for (const who of app.querySelectorAll(`[data-by="${editing}"] .who`)) who.textContent = name;
		if (editing === activeAgent()) headName.textContent = phName.textContent = greeting.querySelector('b')!.textContent = name;
		panel.hidden = true;
		fitHeader();
	};
	const showPanel = (page: string, name = activeAgent()) => {
		profile.close();
		const previous = panel.hidden ? null : panel.querySelector<HTMLElement>('[data-pane]:not([hidden])');
		const before = previous?.dataset.pane;
		panel.hidden = false;
		panel.querySelector('[data-memory]')!.textContent = name === 'Moss' ? 'Use pnpm for the offline deck app.' : 'Keep Thursday afternoons free.';
		panel.querySelector('[data-routine]')!.textContent = name === 'Moss' ? 'Check builds at 09:00' : 'Morning plan at 07:30';
		panel.querySelector('.folio-dialog')!.scrollTop = 0;
		search.value = '';
		filterSettings();
		for (const pane of panel.querySelectorAll<HTMLElement>('[data-pane]')) pane.hidden = pane.dataset.pane !== page;
		updateTheme();
		const pane = panel.querySelector<HTMLElement>(`[data-pane="${page}"]`)!;
		pane.scrollTop = 0;
		settingsNav.hidden = pages.includes(page) || pane.classList.contains('make-step');
		if (!settingsNav.hidden) {
			lastSetting = page === 'spool' ? 'spools' : page;
			for (const button of settingsNav.querySelectorAll<HTMLElement>('[data-panel]')) {
				if (button.dataset.panel === lastSetting) button.setAttribute('aria-current','page');
				else button.removeAttribute('aria-current');
			}
		}
		panel.querySelector('.folio-dialog')!.setAttribute('aria-label', pane.classList.contains('make-step') ? 'New agent' : 'Settings');
		if (before && page !== before) {
			const back = page === 'settings' || page === 'pick-brain' || (before === 'agent' && page === 'agents') ||
				(pages.includes(page) && pages.indexOf(before) > pages.indexOf(page));
			slide(pane, back ? '-20% 0' : '35% 0');
		}
		nav.hidden = !pages.includes(page);
		panel.style.removeProperty('--tint');
		profileActions.hidden = true;
		if (nav.hidden) return;
		editing = name;
		models.edit(name, created.get(name));
		if (!profiles.has(name)) {
			const row = sideList.querySelector<HTMLElement>(`[data-agent="${name}"]`)!;
			profiles.set(name, {name, role: row.dataset.for ?? '', instructions: ''});
		}
		const fields = profileDrafts.get(name) ?? profiles.get(name)!;
		editName.value = fields.name;
		editRole.value = fields.role;
		editInstructions.value = fields.instructions;
		changeProfile();
		if (!editorValues.has(name)) {
			const prefs = new Map(defaults);
			prefs.set('approval', '0');
			prefs.set('busy','2');
			prefs.set('Secluded', String(name === 'Otto'));
			editorValues.set(name, prefs);
		}
		const target = chatFor(editing);
		if (target) {
			const mode = target === chat ? permission.selectedIndex : preferences.get(target) ?? 0;
			values().set('approval', String(mode));
		}
		for (const tab of tabs) tab.setAttribute('aria-pressed', String(tab.dataset.tab === page));
		more.value = pages.indexOf(page) < tabs.length ? '' : page;
		compactPage.value = page;
		pane.scrollTop = 0;
		machine.querySelector('details')!.open = false;
		refreshEditor();
		const row = app.querySelector<SVGSVGElement>(`.side [data-agent="${name}"] svg[data-loop]`)!;
		panel.style.setProperty('--tint', `var(--thread-${row.dataset.color})`);
		panel.querySelector('[data-profile-name]')!.textContent = displayName(name);
		const avatar = row.cloneNode(true) as SVGSVGElement;
		avatar.setAttribute('width','26');
		avatar.setAttribute('height','26');
		panel.querySelector('[data-edit-face]')!.replaceChildren(avatar);
		const example = pane.querySelector('[data-example]');
		if (example) example.textContent = ({skills:'No skills', files:'No files', connections:name === 'Moss' ? 'T3 Code' : 'Acta', activity:'No recent activity'} as Record<string,string>)[page];
		if (page !== 'agent') return;
		profile.edit(name,displayName(name),row,(look,colour) => {
			for (const th of [threadOf(row),threadOf(panel.querySelector(`[data-profile="${name}"] svg`))]) {
				th?.tint(colour);
				th?.character(look);
			}
			if (name === activeAgent()) showLook(look,colour);
		});
	};
	for (const tab of tabs) tab.onclick = () => showPanel(tab.dataset.tab!, editing);
	more.onchange = () => showPanel(more.value, editing);
	compactPage.onchange = () => showPanel(compactPage.value, editing);
	for (const b of app.querySelectorAll<HTMLButtonElement>('[data-panel]')) b.onclick = () => {
		if (b.matches('.gear')) showPanel(lastSetting);
		else if (b.matches('[data-pane]:not([data-pane=all]) > [data-panel=settings]')) showPanel('all');
		else showPanel(b.dataset.panel!);
	};
	for (const b of panel.querySelectorAll<HTMLButtonElement>('[data-spool]')) {
		const access = new Set([b.dataset.spool === 'Gmail' ? 'Biscuit' : b.dataset.spool === 'Acta' ? 'Juniper' : 'Moss']);
		b.onclick = () => {
			showPanel('spool');
			panel.querySelector('[data-spool-title]')!.textContent = b.dataset.spool!;
			for (const input of panel.querySelectorAll<HTMLInputElement>('[data-access]')) {
				const name = input.dataset.access!;
				input.checked = access.has(name);
				input.onchange = () => input.checked ? access.add(name) : access.delete(name);
			}
		};
	}
	for (const b of panel.querySelectorAll<HTMLButtonElement>('[data-profile]')) b.onclick = () => showPanel('agent', b.dataset.profile);
	const making = panel.querySelector<HTMLFormElement>('[data-pane="name-agent"]')!;
	const newName = making.querySelector('input')!;
	let brain = 'Claude';
	const drawNew = () => {
		making.querySelector('[data-new-face] path')!.setAttribute('d', loopPath(automaticFace(newName.value.trim()), 0, false, true));
		making.querySelector<HTMLButtonElement>('[type=submit]')!.disabled = !newName.value.trim();
	};
	const nameAgent = () => {
		showPanel('name-agent');
		making.style.setProperty('--tint', brain === 'Claude' ? 'var(--thread-periwinkle)' : 'var(--thread-apricot)');
		making.querySelector('small')!.textContent = brain === 'Claude' ? '2 of 2' : '3 of 3';
		drawNew();
		newName.focus({preventScroll: true});
		newName.select();
	};
	newName.oninput = drawNew;
	for (const b of app.querySelectorAll<HTMLButtonElement>('[data-new-agent]')) b.onclick = () => {
		if (playing) still();
		drawer(false);
		newName.value = characters.find(c => ![...sideList.querySelectorAll<HTMLElement>('[data-agent]')].some(row => displayName(row.dataset.agent!) === c)) ?? '';
		showPanel('pick-brain');
	};
	for (const b of panel.querySelectorAll<HTMLButtonElement>('[data-program]')) b.onclick = () => {
		brain = b.dataset.program!;
		if (brain === 'Codex') showPanel('sign-in-brain');
		else nameAgent();
	};
	panel.querySelector<HTMLButtonElement>('[data-skip-sign-in]')!.onclick = nameAgent;
	making.onsubmit = e => {
		e.preventDefault();
		const name = newName.value.trim();
		if (!name) return;
		const id = `new-${created.size}` as const;
		created.set(id, brain);
		profiles.set(id, {name, role: '', instructions: ''});
		const row = tpl('demo-new-row');
		row.dataset.agent = id;
		row.dataset.displayName = name;
		row.querySelector('.agent-name')!.textContent = name;
		const svg = row.querySelector('svg')!;
		svg.dataset.loop = automaticFace(name);
		svg.dataset.color = brain === 'Claude' ? 'periwinkle' : 'apricot';
		const entry = document.createElement('button');
		entry.type = 'button';
		entry.dataset.profile = id;
		entry.title = name;
		entry.setAttribute('aria-label', name);
		entry.append(svg.cloneNode(true));
		panel.querySelector('.roster > div')!.append(entry);
		const list = lists.juniper.cloneNode(false) as HTMLElement;
		list.classList.remove('mine');
		list.dataset.newChat = id;
		chatPane.append(list);
		lists[id] = list;
		fills[id] = {used:0, title:'Context', line:'', turn:'0', day:'0'};
		LIVE_TALKS[id] = {...LIVE_TALKS.juniper, name:id, color:svg.dataset.color};
		row.onclick = () => { drawer(false); openChat(id); };
		entry.onclick = () => showPanel('agent', id);
		folderHead.before(row);
		threadsIn(row);
		threadsIn(entry);
		settingsNav.querySelector<HTMLElement>('[data-panel=agents]')!.dataset.find += ` ${name}`;
		panel.querySelector<HTMLElement>('[data-pane=settings] [data-panel=agents] small')!.textContent = String(panel.querySelectorAll('[data-profile]').length);
		models.edit(id,brain);
		panel.hidden = true;
		openChat(id);
	};
	const agentMenu = (row: HTMLElement, e?: MouseEvent) => {
		unmenu();
		const name = row.dataset.agent!;
		const scene = chatFor(name);
		if (scene) openChat(scene);
		const card = tpl('demo-agent-menu');
		menu = card;
		const action = (key: string) => card.querySelector<HTMLButtonElement>(`[data-agent-act="${key}"]`)!;
		const title = (key: string, label: string) => (action(key).querySelector('span')!.textContent = label);
		title('edit', `Edit ${displayName(name)}`);
		action('pins').disabled = !scene;
		card.querySelector('small')!.textContent = scene ? String(pinRows.filter(r => chatOf(r) === chat && pinned.has(r)).length) : '';
		action('browser').disabled = !scene;
		if (scene && spaces.get(chat) === 'Browser') title('browser', 'Hide browser');
		if (row.hasAttribute('data-muted')) title('mute','Unmute sounds');
		const tiles = sideList.querySelector('.pins')!;
		const top = tiles.contains(row);
		if (top) title('pin','Unpin');
		action('folder').disabled = top;
		card.addEventListener('click', ev => {
			const key = (ev.target as Element).closest<HTMLElement>('[data-agent-act]')?.dataset.agentAct;
			if (!key) return;
			unmenu();
			if (key === 'edit') showPanel('agent', name);
			if (key === 'browser') { drawer(false); toggleRemote('Browser'); }
			if (key === 'pins') { drawer(false); showPins(true); }
			if (key === 'mute') row.toggleAttribute('data-muted');
			if (key === 'pin') {
				if (top) sideList.querySelector('.side-line')!.after(row);
				else tiles.append(row);
				row.removeAttribute('data-folder');
				row.classList.toggle('tile', !top);
				row.classList.toggle('agent', top);
				const text = row.querySelector('.tile-name, .agent-text')!;
				text.className = top ? 'agent-text' : 'tile-name';
			}
			if (key === 'folder') {
				if (row.toggleAttribute('data-folder')) folderHead.after(row);
				else folderHead.before(row);
			}
			if (key === 'more') showPanel('agent',name);
		});
		const box = rect(app);
		app.append(card);
		if (!e) return placeUnderPill(card);
		card.style.left = `${Math.max(8, Math.min(rect(sideList).right - box.left - 2, box.width - card.offsetWidth - 8))}px`;
		card.style.top = `${Math.max(8, Math.min(e.clientY / scale - box.top - 21, box.height - card.offsetHeight - 8))}px`;
	};
	details.querySelector<HTMLButtonElement>('[data-show-agent-menu]')!.onclick = () =>
		agentMenu(sideList.querySelector<HTMLElement>(`[data-agent="${activeAgent()}"]`)!);
	sideList.addEventListener('contextmenu', (e) => {
		const row = (e.target as Element).closest<HTMLElement>('[data-agent]');
		if (!row) return;
		e.preventDefault();
		agentMenu(row, e);
	});
	for (const b of panel.querySelectorAll<HTMLButtonElement>('[data-look]')) b.onclick = () => {
		document.querySelector<HTMLButtonElement>(`[data-theme-pick="${b.dataset.look}"]`)?.click();
		updateTheme();
	};
	for (const b of panel.querySelectorAll<HTMLButtonElement>('[data-font]')) b.onclick = () => {
		const code = b.dataset.font === 'Code';
		const family = b.textContent === 'System' ? (code ? 'monospace' : 'system-ui') : '';
		app.style.setProperty(code ? '--mono' : 'font-family',family);
		for (const other of b.parentElement!.querySelectorAll('button')) other.setAttribute('aria-pressed',String(other === b));
	};
	const emojiVisible = panel.querySelector<HTMLInputElement>('[data-emoji-visible]')!;
	emojiVisible.onchange = () => { app.querySelector<HTMLElement>('[data-composer-emoji]')!.hidden = !emojiVisible.checked; };
	const styles = panel.querySelectorAll<HTMLButtonElement>('[data-bubbles]');
	for (const b of styles) b.onclick = () => {
		app.classList.toggle('bubbles',b.dataset.bubbles === 'true');
		for (const label of panel.querySelectorAll('[data-chat-style]')) label.textContent = b.dataset.bubbles === 'true' ? 'Bubbles' : 'Plain replies';
		for (const other of styles) other.setAttribute('aria-pressed', String(b === other));
	};
	panel.querySelector<HTMLButtonElement>('[data-try]')!.onclick = () => {
		panel.hidden = true;
		drawer(false);
		if (!mic?.classList.contains('on')) mic?.click();
	};
	panel.addEventListener('click', (event) => {
		if (event.target === panel || (event.target as Element).closest('[data-dismiss]')) panel.hidden = true;
	});
	document.addEventListener('keydown', (e) => {
		if (e.key !== 'Escape' || e.defaultPrevented || app.querySelector('.keys-scrim:not([hidden])')) return;
		// Close only the top layer. A focused card keeps its layout under a menu.
		const cardMenu = actaSide?.querySelector<HTMLButtonElement>('[aria-expanded=true]');
		if (menu) unmenu();
		else if (!panel.hidden && !profile.menu.hidden) profile.close();
		else if (!always.hidden) { ways(false); moreWays.focus({preventScroll:true}); }
		else if (!panel.hidden && (!making.hidden || panel.querySelector('[data-pane=sign-in-brain]:not([hidden])'))) showPanel('pick-brain');
		else if (!panel.hidden) panel.hidden = true;
		else if (!details.hidden) hideDetails();
		else if (!pop.hidden) showPins(false);
		else if (!card.hidden) showCard(false);
		else if (!plus.hidden) openPlus(false);
		else if (overChat) drawer(false);
		else if (cardMenu) cardMenu.click();
		else if (workspace.classList.contains('focus') && !workspace.hidden) expandSpace(false);
		else if (!workspace.hidden) showSpace();
		else if (desk.classList.contains('focus')) focusDesk(false);
		else if (actaSide?.classList.contains('focus')) actaSide.querySelector<HTMLButtonElement>('[data-focus]')!.click();
		else if (!desk.hidden) desk.querySelector<HTMLButtonElement>('[data-inline-draft]')!.click();
		else if (actaSide && !actaSide.hidden) actaSide.querySelector<HTMLButtonElement>('[data-acta-close]')!.click();
		else return;
		e.preventDefault();
	});

	// The scenes: in each chat, the person's message and the reply, who answers it, and the
	// sidebar's thread that works while it does; in Moss's, its T3 thread's card.
	type Scene = {
		chat: Chat;
		by: string;
		ask: HTMLElement;
		reply: HTMLElement;
		words: ReturnType<typeof writing>;
		thread?: Thread;
		t3: HTMLElement | null;
		steps: HTMLElement | null;
	};
	// The email Biscuit drafted earlier in the Flat group chat, to send, edit or reject.
	app.querySelectorAll<HTMLElement>('.draft').forEach(draft);
	const scenes: Scene[] = (['juniper', 'flat', 'moss'] as const).map((c) => {
		const ask = lists[c].querySelector<HTMLElement>('[data-scene="ask"]')!;
		const reply = lists[c].querySelector<HTMLElement>('[data-scene="reply"]')!;
		return {
			chat: c,
			by: reply.dataset.by!,
			ask,
			reply,
			words: writing(reply.querySelector<HTMLElement>('.said')!),
			thread: threadOf(reply.querySelector('.reply-thread')),
			t3: reply.querySelector<HTMLElement>('.t3'),
			steps: reply.querySelector<HTMLElement>('[data-steps]'),
		};
	});
	/** When the step a reply's line shows started, and the timer that counts it, by its steps. */
	const stepTimes = new Map<HTMLElement, { step: string; since: number; tick: number }>();
	/** A reply's steps as its line shows them: the `n`th going now in the agent's own line after a
	 * dot in its colour, shimmering, with how long it has been on it (app.rs, step_time); after it,
	 * with `thought`, what the agent is thinking about (model.rs, working_line), counted again
	 * from there; or, with none, done, "Took N steps", which opens. Opened while it works, it
	 * shows the steps so far. */
	const stepsAt = (at: HTMLElement, n?: number, thought?: string) => {
		const all = [...at.querySelectorAll<HTMLElement>('.step')];
		const line = at.querySelector<HTMLElement>('[data-steps-line]')!;
		at.classList.toggle('working', n !== undefined);
		at.querySelector('[data-steps-words]')!.textContent =
			n === undefined ? `Took ${all.length} steps` : `${thought ?? all[n - 1].dataset.doing}…`;
		for (const [i, step] of all.entries()) step.hidden = n !== undefined && i >= n;
		const time = at.querySelector<HTMLElement>('[data-steps-time]')!;
		const had = stepTimes.get(at);
		const step = `${n}/${thought ? 'think' : 'tool'}`;
		if (n === undefined) {
			if (had) clearInterval(had.tick);
			stepTimes.delete(at);
			time.textContent = '';
			line.setAttribute('aria-expanded', 'false');
			at.querySelector<HTMLElement>('[data-steps-list]')!.hidden = true;
		} else if (had?.step !== step) {
			if (had) clearInterval(had.tick);
			const since = performance.now();
			const show = () => {
				const secs = Math.floor((performance.now() - since) / 1000);
				time.textContent = secs < 60 ? `${secs}s` : `${Math.floor(secs / 60)}m ${secs % 60}s`;
			};
			show();
			stepTimes.set(at, { step, since, tick: window.setInterval(show, 250) });
		}
	};
	for (const s of scenes) {
		const at = s.steps;
		if (!at) continue;
		const line = at.querySelector<HTMLElement>('[data-steps-line]')!;
		const list = at.querySelector<HTMLElement>('[data-steps-list]')!;
		line.addEventListener('click', () => {
			list.hidden = !list.hidden;
			line.setAttribute('aria-expanded', String(!list.hidden));
		});
		for (const step of at.querySelectorAll<HTMLElement>('.step')) {
			const call = step.querySelector<HTMLElement>('.step-call')!;
			const button = step.querySelector<HTMLButtonElement>('.step-line')!;
			button.addEventListener('click', () => {
				call.hidden = !call.hidden;
				button.setAttribute('aria-expanded', String(!call.hidden));
			});
		}
	}
	/** Moss's T3 thread as its card shows it: Working, with the minutes it has run and the step
	 * going now, or, with no step, Done with what it said and its pull request. */
	const t3 = (at: HTMLElement, steps: number, step?: [string, string]) => {
		at.classList.toggle('done', !step);
		at.querySelector('[data-t3-state]')!.textContent = step ? 'Working' : 'Done';
		at.querySelector('[data-t3-run]')!.textContent = `Run 1 · ${steps} ${steps === 1 ? 'step' : 'steps'}`;
		at.querySelector('[data-t3-time]')!.textContent = step ? `${steps} m` : 'just now';
		if (step) {
			at.querySelector('[data-t3-doing]')!.textContent = step[0];
			at.querySelector('[data-t3-raw]')!.textContent = step[1];
		}
	};
	/** A message comes into its chat, and its pin with it. */
	const send = (row: HTMLElement) => {
		row.classList.remove('unsent');
		row.classList.add('fresh');
		drawPins();
	};
	/** A scene as it ends: both messages there, the reply whole, and its T3 thread done. */
	const end = (s: Scene) => {
		for (const row of [s.ask, s.reply]) row.classList.remove('unsent');
		s.words.all();
		s.thread?.set('idle');
		preview(s.by, '', 'idle');
		if (s.chat === 'flat') fills.flat = PIP_FILL;
		if (s.steps) {
			stepsAt(s.steps);
			s.reply.querySelector<HTMLElement>('.said')!.hidden = false;
		}
		if (access && s.reply.contains(access)) {
			access.hidden = false;
			answerAccess('allow');
		}
		if (s.t3) {
			s.t3.hidden = false;
			t3(s.t3, T3_STEPS.length);
			command.hidden = !result.hidden;
		}
	};

	let run = 0;
	let onScreen = false;
	let playing = false;
	const wait = (ms: number, id: number) =>
		new Promise<void>((done, fail) => {
			const step = () => {
				if (id !== run) return fail(new Stopped());
				if (!onScreen || document.hidden) {
					// Hold the moment until it's seen again.
					setTimeout(step, 250);
					return;
				}
				done();
			};
			setTimeout(step, ms);
		});

	/** One scene: its chat opened, the person's message typed and sent, and the agent's reply
	 * written in once it has thought; in the group chat, once the router has picked it. */
	async function scene(s: Scene, id: number) {
		openChat(s.chat);
		await wait(1000, id);
		const said = s.ask.querySelector('.bubble')!.textContent!.trim();
		const words = document.createTextNode('');
		typed.append(words);
		for (let i = 1; i <= said.length; i++) {
			words.data = said.slice(0, i);
			await wait(said[i - 1] === ' ' ? 70 : 38 + Math.random() * 40, id);
		}
		await wait(400, id);
		typed.replaceChildren();
		send(s.ask);
		app.classList.add('busy');
		// About a second for the router's pick, on its warm session.
		if (s.chat === 'flat') await wait(900, id);
		const work = (mood: Mood, text: string) => {
			preview(s.by, text, mood);
			if (s.chat !== 'flat') head.set(mood);
		};
		work('thinking', 'Thinking');
		await wait(1300, id);
		// Its steps, one at a time, each the line under its name while it goes, and in the
		// sidebar after its name; then they fold to how many it took.
		if (s.steps) {
			const all = s.steps.querySelectorAll<HTMLElement>('.step');
			// Its words' bubble waits for its words.
			const said = s.reply.querySelector<HTMLElement>('.said')!;
			said.hidden = true;
			send(s.reply);
			s.thread?.set('tool');
			for (const [i, step] of all.entries()) {
				stepsAt(s.steps, i + 1);
				work('tool', step.dataset.doing!);
				// Its call waits on loom's card for the access it lacks, allowed a moment later.
				if (step.dataset.asks && access && s.reply.contains(access)) {
					access.hidden = false;
					await Promise.race([wait(1400, id), new Promise<void>((done) => (accessAnswered = done))]);
					accessAnswered = null;
					answerAccess('allow');
				}
				await wait(1600, id);
				// Thinking about what it gave, before the next.
				if (step.dataset.thought) {
					stepsAt(s.steps, i + 1, step.dataset.thought);
					work('thinking', step.dataset.thought);
					await wait(1800, id);
				}
			}
			stepsAt(s.steps);
			said.hidden = false;
		}
		work('writing', '');
		send(s.reply);
		s.thread?.set('writing');
		// In a group chat a live reply has Stop on its line (room_view.rs, route_line).
		const stop = s.reply.querySelector<HTMLElement>('[data-routed-stop]');
		if (stop) stop.hidden = false;
		for (const step of s.words.steps) {
			step();
			await wait(45 + Math.random() * 70, id);
		}
		if (stop) stop.hidden = true;
		s.thread?.set('idle');
		work('idle', '');
		app.classList.remove('busy');
		// The header's ring is the member's that answered last.
		if (s.chat === 'flat') {
			fills.flat = PIP_FILL;
			drawContext();
		}
		// Its T3 thread's card comes under it, works a step a minute, and then is done.
		if (s.t3) {
			await wait(600, id);
			t3(s.t3, 1, T3_STEPS[0]);
			s.t3.hidden = false;
			for (let m = 1; m < T3_STEPS.length; m++) {
				await wait(1500, id);
				t3(s.t3, m + 1, T3_STEPS[m]);
			}
			await wait(1500, id);
			t3(s.t3, T3_STEPS.length);
			command.hidden = !result.hidden;
		}
	}

	/** The scenes, once, each chat after a few seconds' rest; then it stays still. */
	async function playAll() {
		const id = ++run;
		playing = true;
		for (const s of scenes) {
			for (const row of [s.ask, s.reply]) row.classList.add('unsent');
			s.words.clear();
			if (s.t3) s.t3.hidden = true;
		}
		if (access) access.hidden = true;
		drawPins();
		try {
			for (const [i, s] of scenes.entries()) {
				if (i > 0) await wait(3500, id);
				await scene(s, id);
			}
			playing = false;
		} catch (e) {
			if (!(e instanceof Stopped)) throw e;
		}
	}

	/** Every chat as its scene ends, and nothing playing: with reduced motion, or once the
	 * visitor clicks in it. */
	function still() {
		run++;
		playing = false;
		typed.replaceChildren();
		app.classList.remove('busy');
		head.set('idle');
		for (const s of scenes) end(s);
		connectSpool(true);
		drawPins();
		drawContext();
	}
	app.addEventListener(
		'pointerdown',
		(e) => {
			// Answering the access card or opening the working line's steps leaves the scene playing.
			if (playing && !(e.target as Element).closest('[data-access-card] [data-answer], [data-steps]')) still();
		},
		{ capture: true },
	);

	// Live mode (docs/voice.md, "Live mode"; desktop/src/model/live.rs), from the composer's voice mode, in an
	// agent's chat: its view in the chat's place, its head in the header's, and a talk on a clock
	// of its own, which stops off screen and in a hidden tab. End leaves the talk in the chat.
	const liveView = app.querySelector<HTMLElement>('[data-live]')!;
	const liveHead = app.querySelector<HTMLElement>('[data-live-head]')!;
	const portrait = liveView.querySelector<SVGPathElement>('[data-live-loop] path')!;
	const liveWords = liveView.querySelector<HTMLElement>('[data-live-words]')!;
	const liveState = liveHead.querySelector<HTMLElement>('[data-live-state]')!;
	const liveTime = liveHead.querySelector<HTMLElement>('[data-live-time]')!;
	const textBtn = liveView.querySelector<HTMLButtonElement>('[data-live-text]')!;
	const muteBtn = liveView.querySelector<HTMLButtonElement>('[data-live-mute]')!;
	const stillLive = matchMedia('(prefers-reduced-motion: reduce)');
	type Talk = { you: Said[]; sent: number; speak: number; sentences: Said[][]; reply: Said[]; done: number };
	let living: { chat: AgentChat; talk: Talk; began: number } | null = null;
	/** The talk's own clock, in ms, which runs only while the view is seen. */
	let clock = 0;
	let last = 0;
	let raf = 0;
	let level = 0;
	let muted = false;
	let liveSeen = false;
	let drawnWords = '';
	let drawnState = '';
	const talkOf = (c: AgentChat): Talk => {
		const t = LIVE_TALKS[c];
		const you = spoken(t.ask.split(' '), 900, 1.15);
		const sent = you[you.length - 1].end + 800;
		const speak = sent + 1000;
		const sentences: Said[][] = [];
		let at = speak;
		for (const s of t.reply) {
			const said = spoken(s.split(' '), at, 1);
			sentences.push(said);
			at = said[said.length - 1].end + 380;
		}
		return { you, sent, speak, sentences, reply: sentences.flat(), done: at - 80 };
	};
	const stateAt = (t: Talk, e: number) => (e < t.sent ? 'Listening' : e < t.speak ? 'Thinking' : e < t.done ? 'Speaking' : 'Listening');
	/** The words under the thread at `e`: yours as they come, then the sentence being said, its
	 * words in ink once they're said. */
	const drawWords = (t: Talk, e: number) => {
		const still = stillLive.matches;
		let words: Said[] = [];
		let lit = (_: Said) => true;
		if (e < t.speak) words = t.you.filter((w) => w.at <= e || (still && e >= t.you[0].at));
		else if (still) words = t.reply;
		else {
			let n = 0;
			while (n + 1 < t.sentences.length && t.sentences[n + 1][0].at <= e) n++;
			words = t.sentences[n];
			lit = (w) => w.at <= e || e >= t.done;
		}
		const key = words.map((w) => (lit(w) ? w.w : `_${w.w}`)).join(' ');
		if (key === drawnWords) return;
		drawnWords = key;
		liveWords.replaceChildren(
			...words.flatMap((w, i) => {
				const span = document.createElement('span');
				span.textContent = w.w;
				if (lit(w)) span.className = 'on';
				return i ? [' ', span] : [span];
			}),
		);
	};
	const drawPortrait = (t: number) => {
		const beat = stillLive.matches || muted ? 0 : Math.sin(t * (drawnState === 'Speaking' ? 7 : 2.9)) * (0.28 + level);
		portrait.setAttribute('d',lookPath(looks.get(activeAgent()) ?? head.svg.dataset.loop!,true,beat,!stillLive.matches && t % 5.1 > 4.97));
		portrait.style.stroke = muted ? 'var(--ink-3)' : 'var(--tint)';
	};
	/** What the thread follows at `e`: the speech's level while the agent speaks, half the mic's
	 * while you talk, nearly nothing while it thinks or listens to a quiet room, and nothing muted. */
	const targetAt = (t: Talk, e: number, state: string) => {
		if (muted) return 0;
		if (state === 'Speaking') return Math.max(0.04, levelIn(t.reply, e));
		if (state === 'Thinking') return LIVE_THINKING;
		const heard = e < t.sent ? levelIn(t.you, e) : 0;
		return heard > 0 ? heard * LIVE_MIC : 0.02 + 0.01 * Math.sin(e / 310);
	};
	const frame = (ms: number) => {
		raf = 0;
		if (!living) return;
		if (!liveSeen || document.hidden) {
			last = 0;
			return;
		}
		const dt = last ? Math.min((ms - last) / 1000, 0.1) : 0;
		last = ms;
		clock += dt * 1000;
		const { talk } = living;
		const state = stateAt(talk, clock);
		const target = targetAt(talk, clock, state);
		level += (target - level) * (1 - Math.exp(-dt / (target > level ? LIVE_RISE : LIVE_FALL)));
		if (state !== drawnState) {
			drawnState = state;
			liveState.textContent = state;
		}
		drawWords(talk, clock);
		drawPortrait(clock / 1000);
		const run = Math.floor((Date.now() - living.began) / 1000);
		liveTime.textContent = `${Math.floor(run / 60)}:${String(run % 60).padStart(2, '0')}`;
		raf = requestAnimationFrame(frame);
	};
	const kickLive = () => {
		if (living && !raf) raf = requestAnimationFrame(frame);
	};
	new IntersectionObserver((entries) => {
		liveSeen = entries[entries.length - 1].isIntersecting;
		kickLive();
	}).observe(app);
	document.addEventListener('visibilitychange', kickLive);
	stillLive.addEventListener('change', () => {
		drawnWords = '';
	});

	mainBtn.addEventListener('click', () => {
		if (living || chat === 'flat' || mainBtn.dataset.main !== 'live') return;
		if (!pop.hidden) showPins(false);
		showCard(false);
		openPlus(false);
		unreply();
		const side = app.querySelector<HTMLElement>('[data-acta-side]');
		if (side) side.hidden = true;
		living = { chat, talk: talkOf(chat), began: Date.now() };
		clock = 0;
		last = 0;
		level = 0;
		muted = false;
		drawnWords = '';
		drawnState = '';
		muteBtn.setAttribute('aria-pressed', 'false');
		liveWords.replaceChildren();
		liveHead.querySelector('[data-live-name]')!.textContent = displayName(LIVE_TALKS[chat].name);
		liveState.textContent = 'Listening';
		liveTime.textContent = '0:00';
		app.classList.add('living');
		drawPortrait(0);
		kickLive();
	});
	textBtn.addEventListener('click', () => {
		const on = textBtn.getAttribute('aria-pressed') !== 'true';
		textBtn.setAttribute('aria-pressed', String(on));
		liveWords.classList.toggle('off', !on);
	});
	muteBtn.addEventListener('click', () => {
		muted = muteBtn.getAttribute('aria-pressed') !== 'true';
		muteBtn.setAttribute('aria-pressed', String(muted));
	});
	liveView.querySelector('[data-live-end]')!.addEventListener('click', endLive);
	liveHead.querySelector('.head-bar')!.addEventListener('click', () => drawer(true));
	/** End: the chat back, with the talk in it as messages once what you said was sent. */
	function endLive() {
		if (!living) return;
		const { chat: at, talk } = living;
		living = null;
		cancelAnimationFrame(raf);
		raf = 0;
		app.classList.remove('living');
		if (clock >= talk.sent) {
			const t = LIVE_TALKS[at];
			const list = lists[at];
			const lines = list.querySelectorAll('.time-line');
			const when = 'Today 11:32';
			const latest = lines[lines.length - 1];
			if (latest && latest.textContent !== when) {
				// A copy of the chat's own, so the page's styles reach it.
				const line = latest.cloneNode() as HTMLElement;
				line.textContent = when;
				list.append(line);
			}
			const you = tpl('demo-live-you');
			you.querySelector('.bubble')!.textContent = t.ask;
			const reply = tpl('demo-live-reply');
			reply.dataset.by = t.name;
			reply.querySelector('.who')!.textContent = displayName(t.name);
			reply.querySelector('.said p')!.textContent = t.reply.join(' ');
			reply.querySelector('svg[data-thread]')!.setAttribute('data-color', t.color);
			list.append(you, reply);
			startChat();
			threadsIn(reply);
			for (const row of [you, reply]) {
				wire(row);
				send(row);
			}
		}
		fitHeader();
	}

	// Agents' Weft views (docs/weft.md, "Weft"), drawn by Weft's web renderer from the trees built
	// at build time (scripts/site_views.calx), with the agent's colour as their accent. The
	// renderer follows `data-loom-theme`, so it's the site's theme, or none to follow the
	// system's, and each is drawn again when that changes.
	const views = [...app.querySelectorAll<HTMLElement>('[data-weft]')];
	// A view marked `data-live-view` is a live view (docs/weft.md, "Live views"): Juniper's 5k view keeps
	// itself up to date from the runs until 22:00, with its line under it as the apps draw it
	// (weft.js, `opts.live`). Its controls, and the same in its menu, do what they do in the app:
	// Update now updates it a moment later, Renew updates it and starts it over, Pause and Resume,
	// and Stop ends it, keeping what it showed. "Updated 2 min ago" keeps up with the clock.
	const lives = new Map<HTMLElement, Live>();
	for (const el of views) {
		if (el.dataset.liveView !== undefined) lives.set(el, { id: 'r_5k', state: 'live', ends: 'until 22:00', updated: Date.now() - 2 * 60_000, count: 31 });
	}
	const drawView = (el: HTMLElement) => {
		const live = lives.get(el);
		const view = JSON.parse(el.dataset.weft!);
		weft.render(live ? { ...view, live } : view, el, {
			accent: el.dataset.accent, sound: false, reply: el.classList.contains('placed-view'),
			live: live && { act: (command) => liveAct(el, command) },
			onPress: el.hasAttribute('data-booking') ? (press) => {
				if (!press.submit) return;
				// The demo has no instance. Keep the answer in this chat, not a real booking.
				const errors: Record<string, string> = {};
				const fields = el.querySelectorAll<HTMLInputElement>('input[name="Name"], input[name="Date"]');
				for (const field of fields) {
					if (!field.value.trim()) errors[field.closest<HTMLElement>('[data-weft]')!.dataset.weft!] = `Enter a ${field.name.toLowerCase()}`;
				}
				if (Object.keys(errors).length) return weft.invalid(el, errors);
				type Part = { t: string; c?: Part[]; disabled?: boolean; press?: { submit?: boolean } };
				const lock = (part: Part) => {
					if (part.press?.submit) {
						Object.assign(part, { t: 'text', press: undefined, s: { fg: '@ink-2', size: 13 }, runs: [{ text: 'Sent to Juniper' }] });
					} else if (['input', 'select', 'toggle'].includes(part.t)) part.disabled = true;
					part.c?.forEach(lock);
				};
				lock(view.tree);
				el.dataset.weft = JSON.stringify(view);
				drawView(el);
			} : undefined,
		});
	};
	const liveAct = (el: HTMLElement, command: string) => {
		const l = lives.get(el);
		if (!l) return;
		const updated = () => Object.assign(l, { updating: false, updated: Date.now(), count: l.count + 1 });
		if (command === 'live.run') {
			l.updating = true;
			setTimeout(() => {
				updated();
				drawView(el);
			}, 1400);
		} else if (command === 'live.renew') Object.assign(updated(), { state: 'live', why: undefined, ended: undefined });
		else if (command === 'live.pause') Object.assign(l, { state: 'paused', why: 'Paused.' });
		else if (command === 'live.resume') l.state = 'live';
		else if (command === 'live.stop') Object.assign(l, { state: 'ended', why: 'Your person stopped it.', ended: Date.now(), updating: false });
		drawView(el);
	};
	setInterval(() => lives.forEach((l, el) => l.state === 'live' && !l.updating && drawView(el)), 30_000);
	const drawViews = () => {
		const set = document.documentElement.dataset.theme;
		if (set) document.documentElement.dataset.loomTheme = set;
		else delete document.documentElement.dataset.loomTheme;
		for (const el of views) drawView(el);
	};
	matchMedia('(prefers-color-scheme: dark)').addEventListener('change', drawViews);
	new MutationObserver(drawViews).observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
	drawViews();

	// Ctrl+K, the quick switcher, and Ctrl+/, the shortcut list (keys.ts). A message found opens its
	// chat, the scenes ended first as a click would end them, and is lit as Jump in the pins lights it.
	keysIn(app, {
		words: wordsOf,
		who: whoOf,
		current: row => chatOf(row) === chat,
		panel: (page, agent) => showPanel(page === 'settings' ? lastSetting : page, agent),
		savedApp: () => {
			panel.hidden = true;
			if (chat === 'flat') inline = true;
			showSpace('Tracker');
			arrangeDraft();
		},
		pause: () => { if (playing) still(); },
		bar: toggleBar,
		open: (row) => {
			panel.hidden = true;
			if (desk.classList.contains('focus')) focusDesk(false);
			if (actaSide?.classList.contains('focus')) actaSide.querySelector<HTMLButtonElement>('[data-focus]')!.click();
			const to = chatOf(row);
			const sel = to === 'flat' ? '[data-room="Flat"]' : `.agent[data-agent="${to === 'moss' ? 'Moss' : 'Juniper'}"]`;
			app.querySelector<HTMLElement>(sel)?.click();
			row.scrollIntoView({ block: 'center' });
			flash(row);
		},
	});

	const reduced = matchMedia('(prefers-reduced-motion: reduce)');
	reduced.addEventListener('change', () => {
		if (reduced.matches && playing) still();
	});
	// The newest entry: a scroll before the first callback brings both in one batch.
	new IntersectionObserver((entries) => (onScreen = entries[entries.length - 1].isIntersecting)).observe(app);
	if (reduced.matches) still();
	else playAll();
}
