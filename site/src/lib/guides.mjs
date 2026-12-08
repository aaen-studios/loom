// The user guides in site/docs, read once per build for llms-full.txt, in the order their README
// lists them, with each relative link made a whole address on GitHub, where the guides are read.
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { GITHUB } from './site.mjs';

const DIR = resolve(process.cwd(), 'docs');
const BASE = `${GITHUB}/blob/main/site/docs/`;

/** A guide's Markdown with its relative links and pictures pointing at GitHub. */
function absolute(/** @type {string} */ md) {
	return md.replace(/(\]\()([^)\s]+)(\))/g, (whole, open, href, close) =>
		/^[a-z][a-z0-9+.-]*:|^#/i.test(href) ? whole : `${open}${new URL(href, BASE).href}${close}`,
	);
}

/** Every guide, the README's own list first and in its order: { file, url, text }. */
export function guides() {
	const index = readFileSync(resolve(DIR, 'README.md'), 'utf8');
	const files = [...new Set([...index.matchAll(/\]\(([a-z0-9-]+\.md)[)#]/g)].map((m) => m[1]))];
	return files.map((file) => ({ file, url: `${BASE}${file}`, text: absolute(readFileSync(resolve(DIR, file), 'utf8')).trim() }));
}
