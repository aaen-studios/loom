// Credits in release notes, as loom.rip's changelog draws them: the same as the apps'
// What's new (shared/credits.calx, which this follows line by line, and
// release-notes/README.md, "Credits"). Each entry's credit lines become a short tag at the end
// of its words, "@kari-n and @olahansen · #540 and #541", and the people credited go in a
// Thanks area at the end, one row per person with their GitHub picture.

const REPO = 'https://github.com/aaen-studios/loom';
const KINDS = /** @type {const} */ (['contributed', 'reported', 'suggested']);
const SHOWN = 3;

/**
 * @typedef {{ kind: string, who: string, github: boolean, refs: number[], entry: string }} Credit
 * @typedef {{ who: string, github: boolean, contributed: number[], reported: number[], suggested: number[], loose: [string, string][] }} Person
 */

/** @param {string} s */
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

/** Elliot's own account, never credited: loom is his, and his agents commit as him. @param {string} login */
const isSelf = (login) => login.toLowerCase() === 'ellipog';

/** @param {string} text */
function kindAt(text) {
	if (text.startsWith('Contributed by ')) return 'contributed';
	if (text.startsWith('Reported by ')) return 'reported';
	if (text.startsWith('Suggested by ')) return 'suggested';
	return '';
}

/** Whether a line, without its indent or list mark, is a credit line. @param {string} text */
export const isLine = (text) => kindAt(text.trim()) !== '';

/** @param {string} text */
function numberOf(text) {
	const t = text.trim().replace(/^#/, '').replace(/[.,;]+$/, '');
	return /^\d+$/.test(t) ? Number(t) : undefined;
}

/** A credit line's sentences, each starting with its kind. @param {string} text */
function sentences(text) {
	/** @type {string[]} */
	const out = [];
	let rest = text.trim();
	while (rest) {
		let cut = rest.length;
		let at = 1;
		while (at + 2 < rest.length) {
			const i = rest.indexOf('. ', at);
			if (i < 0) break;
			if (kindAt(rest.slice(i + 2))) {
				cut = i + 1;
				break;
			}
			at = i + 2;
		}
		const sentence = rest.slice(0, cut).trim().replace(/\.+$/, '');
		if (sentence) out.push(sentence);
		rest = rest.slice(cut).trimStart().replace(/^\./, '').trimStart();
	}
	return out;
}

/**
 * A credit line's credits, under the entry `entry`. Elliot's own are left out.
 * @param {string} text
 * @param {string} entry
 * @returns {Credit[]}
 */
export function parse(text, entry) {
	/** @type {Credit[]} */
	const out = [];
	for (const s of sentences(text)) {
		const kind = kindAt(s);
		if (!kind) continue;
		const body = s.slice(kind.length + 4);
		const pieces = body.replaceAll(', and ', '\u001f').replaceAll(', ', '\u001f').replaceAll(' and ', '\u001f').split('\u001f');
		/** @type {Credit[]} */
		const mine = [];
		for (const raw of pieces) {
			let p = raw.trim().replace(/^by /, '').trim();
			if (!p) continue;
			if (p.startsWith('#')) {
				const n = numberOf(p);
				if (n !== undefined && mine.length) mine[mine.length - 1].refs.push(n);
				continue;
			}
			/** @type {number[]} */
			const refs = [];
			const at = p.indexOf(' in ');
			if (at >= 0) {
				const n = numberOf(p.slice(at + 4));
				if (n !== undefined) {
					refs.push(n);
					p = p.slice(0, at).trim();
				}
			}
			const github = p.startsWith('@');
			const who = p.replace(/^@/, '').trim();
			if (who) mine.push({ kind, who, github, refs, entry });
		}
		out.push(...mine.filter((c) => !(c.github && isSelf(c.who))));
	}
	return out;
}

/** @param {string[]} xs */
const andList = (xs) => (xs.length <= 1 ? xs.join('') : `${xs.slice(0, -1).join(', ')} and ${xs[xs.length - 1]}`);

/** @param {string} who @param {boolean} github */
const nameOf = (who, github) => (github ? `<a href="https://github.com/${esc(who)}">@${esc(who)}</a>` : esc(who));

/** @param {number} n */
const refOf = (n) => `<a href="${REPO}/issues/${n}">#${n}</a>`;

/** @param {number[]} ns */
const sorted = (ns) => [...new Set(ns)].sort((a, b) => a - b);

/**
 * An entry's tag: up to three people, contributors first, then "and N others"; up to three
 * numbers, then "and N more". HTML.
 * @param {Credit[]} credits
 */
export function tag(credits) {
	/** @type {string[]} */
	const names = [];
	/** @type {string[]} */
	const seen = [];
	/** @type {number[]} */
	const refs = [];
	for (const k of KINDS) {
		for (const c of credits) {
			if (c.kind !== k) continue;
			refs.push(...c.refs);
			if (seen.includes(c.who.toLowerCase())) continue;
			seen.push(c.who.toLowerCase());
			names.push(nameOf(c.who, c.github));
		}
	}
	if (names.length > SHOWN) names.splice(SHOWN - 1, names.length, `${names.length - (SHOWN - 1)} others`);
	const numbers = sorted(refs).map(refOf);
	if (numbers.length > SHOWN) numbers.splice(SHOWN - 1, numbers.length, `${numbers.length - (SHOWN - 1)} more`);
	return numbers.length ? `${andList(names)} · ${andList(numbers)}` : andList(names);
}

/**
 * The people credited, each once, sorted by name whatever its case.
 * @param {Credit[]} credits
 * @returns {Person[]}
 */
export function people(credits) {
	/** @type {Person[]} */
	const out = [];
	for (const c of credits) {
		let p = out.find((x) => x.who.toLowerCase() === c.who.toLowerCase() && x.github === c.github);
		if (!p) {
			p = { who: c.who, github: c.github, contributed: [], reported: [], suggested: [], loose: [] };
			out.push(p);
		}
		if (!c.refs.length) {
			if (c.entry) p.loose.push([c.kind, c.entry]);
		} else {
			p[/** @type {'contributed' | 'reported' | 'suggested'} */ (c.kind)].push(...c.refs);
		}
	}
	return out.sort((a, b) => (a.who.toLowerCase() < b.who.toLowerCase() ? -1 : a.who.toLowerCase() > b.who.toLowerCase() ? 1 : 0));
}

/** What a person did, after their name in Thanks. HTML. @param {Person} p */
export function deeds(p) {
	/** @type {string[]} */
	const parts = [];
	for (const k of KINDS) {
		const numbers = sorted(p[k]).map(refOf);
		if (numbers.length) parts.push(`${k} ${andList(numbers)}`);
	}
	for (const [k, entry] of p.loose) parts.push(`${k} “${esc(entry.replace(/\.$/, ''))}”`);
	if (parts.length <= 1) return parts.join('');
	if (parts.length === 2) return parts[0].includes(' and ') ? `${parts[0]}, and ${parts[1]}` : `${parts[0]} and ${parts[1]}`;
	return `${parts.slice(0, -1).join(', ')}, and ${parts[parts.length - 1]}`;
}

/** @param {string} line */
function headline(line) {
	const t = line.trim().replace(/^[-*] /, '');
	const m = /^\*\*(.+?)\*\*/.exec(t);
	return m ? m[1].trim() : t;
}

/**
 * Notes as written, with each entry's credit lines as its tag, `<small class="credit">`, at
 * the end of its own words, and the credit lines under `## Thanks` taken out; and the people
 * for Thanks. Notes with no credits come back as they were.
 * @param {string} notes
 * @returns {{ markdown: string, people: Person[] }}
 */
export function render(notes) {
	const lines = notes.replace(/\r\n/g, '\n').split('\n');
	/** @type {string[]} */
	const out = [];
	/** @type {Credit[]} */
	const all = [];
	let credited = false;
	/** @type {number | undefined} */
	let wordsEnd;
	let wordsOpen = false;
	let entry = '';
	/** @type {Credit[]} */
	let mine = [];
	let inThanks = false;
	/** @type {string[]} */
	const thanksWords = [];
	let fenced = false;
	const flush = () => {
		if (wordsEnd !== undefined && mine.length) out[wordsEnd] += ` <small class="credit">${tag(mine)}</small>`;
		mine = [];
	};
	for (const line of lines) {
		const t = line.trim();
		const fence = t.startsWith('```') || t.startsWith('~~~');
		if (fence) fenced = !fenced;
		if (fenced || fence) {
			out.push(line);
			continue;
		}
		const heading = /^#{1,2} (.*)$/.exec(t);
		if (heading) {
			flush();
			wordsEnd = undefined;
			inThanks = heading[1].trim().toLowerCase() === 'thanks';
			if (inThanks) {
				credited = true;
				continue;
			}
			out.push(line);
			continue;
		}
		if (inThanks) {
			const bare = t.replace(/^[-*] /, '');
			if (isLine(bare)) all.push(...parse(bare, ''));
			else if (t) thanksWords.push(line);
			continue;
		}
		const indented = line.startsWith(' ') || line.startsWith('\t');
		if (indented && isLine(t)) {
			credited = true;
			const these = parse(t, entry);
			all.push(...these);
			if (wordsEnd !== undefined) mine.push(...these);
			continue;
		}
		if (line.startsWith('- ') || line.startsWith('* ')) {
			flush();
			wordsEnd = out.length;
			wordsOpen = true;
			entry = headline(line);
			out.push(line);
			continue;
		}
		if (wordsEnd !== undefined) {
			if (!t || (indented && /^[-*] /.test(line.trimStart()))) wordsOpen = false;
			else if (indented && wordsOpen) wordsEnd = out.length;
			else if (!indented) {
				flush();
				wordsEnd = undefined;
			}
		}
		out.push(line);
	}
	flush();
	if (!credited) return { markdown: notes, people: [] };
	let markdown = out.join('\n').trim();
	if (thanksWords.length) markdown += `\n\n## Thanks\n\n${thanksWords.join('\n')}`;
	return { markdown, people: people(all) };
}

/**
 * Thanks, as HTML: the area's name, then a row for each person, their GitHub picture (or the
 * first letter of their name), their name and what they did.
 * @param {Person[]} folks
 */
export function thanks(folks) {
	if (!folks.length) return '';
	const rows = folks
		.map((p) => {
			const pic = p.github
				? `<img class="avatar" src="https://github.com/${esc(p.who)}.png?size=64" alt="" width="20" height="20" loading="lazy">`
				: `<span class="avatar initial" aria-hidden="true">${esc(p.who.slice(0, 1).toUpperCase())}</span>`;
			return `<li>${pic}<span><strong>${nameOf(p.who, p.github)}</strong> ${deeds(p)}.</span></li>`;
		})
		.join('');
	return `<h2>Thanks</h2><ul class="thanks">${rows}</ul>`;
}
