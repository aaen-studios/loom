// The shop's pages on loom.rip (src/pages/shop/index.astro): which one the address is, and what each
// asks the shop's API at /shop/api (shop/README.md). The page is the same for every /shop address,
// so this draws the one asked for and hides the rest.

type Me = {
	signed_in: boolean;
	// Signed out, whether each way to sign in is on; signed in, the GitHub login and email address.
	github?: boolean | string;
	email?: boolean | string;
	handle?: string;
	name?: string;
	picture?: string;
	admin?: boolean;
};

export type Answer = { status: number; body: Record<string, unknown> };

export async function call(path: string, body?: object): Promise<Answer> {
	const r = await fetch(`/shop/api${path}`, {
		method: body ? 'POST' : 'GET',
		headers: body ? { 'Content-Type': 'application/json' } : {},
		body: body ? JSON.stringify(body) : undefined,
		credentials: 'same-origin',
		cache: 'no-store',
	});
	let parsed: Record<string, unknown> = {};
	try {
		parsed = await r.json();
	} catch {
		// Not the shop's JSON: a proxy's page, when the shop is down.
	}
	return { status: r.status, body: parsed };
}

export function message(a: Answer): string {
	const e = a.body.error as { message?: string } | undefined;
	return e?.message ?? "The shop can't be reached. Try again in a minute.";
}

// The pages worth finding in a search: browsing, an author's and a package's. The page is built once
// as /shop/, so each says here which address it is, and the rest ask not to be indexed.
const LISTED = new Set(['browse', 'author', 'package']);

function show(name: string): HTMLElement {
	let shown: HTMLElement | null = null;
	for (const v of document.querySelectorAll<HTMLElement>('[data-view]')) {
		v.hidden = v.dataset.view !== name;
		if (!v.hidden) shown = v;
	}
	const robots = document.querySelector<HTMLMetaElement>('meta[name="robots"]');
	const canonical = document.querySelector<HTMLLinkElement>('link[rel="canonical"]');
	if (LISTED.has(name)) {
		const here = `${location.origin}${location.pathname.replace(/\/*$/, '/')}`;
		canonical?.setAttribute('href', here);
		document.querySelector('meta[property="og:url"]')?.setAttribute('content', here);
	} else {
		robots?.setAttribute('content', 'noindex');
		canonical?.remove();
	}
	return shown!;
}

function say(view: HTMLElement, text: string, bad = false) {
	const p = view.querySelector<HTMLElement>('[data-said]')!;
	p.textContent = text;
	p.classList.toggle('bad', bad);
	p.hidden = false;
}

// The header's end: the person signed in, with their picture, or Sign in.
function account(me: Me | null) {
	const a = document.querySelector<HTMLAnchorElement>('[data-account]');
	if (!a) return;
	a.replaceChildren();
	if (me?.signed_in) {
		if (me.picture) {
			const img = document.createElement('img');
			img.src = me.picture;
			img.alt = '';
			a.append(img);
		}
		a.append(me.handle ?? '');
		a.href = '/shop/account';
		a.classList.remove('out');
	} else {
		// Until the shop has a way to sign in, there's nothing to offer.
		if (!me?.github && !me?.email) return;
		a.textContent = 'Sign in';
		a.href = `/shop/sign-in?next=${encodeURIComponent(location.pathname + location.search)}`;
		a.classList.add('out');
	}
	a.hidden = false;
}

const ERRORS: Record<string, string> = {
	github: "Signing in with GitHub didn't work. Try again.",
	expired: 'That link has run out. Email yourself a new one.',
	banned: "This account can't sign in to the shop.",
};

// Sign in, then go on to `next`: GitHub, or a link by email.
function signIn(me: Me, next: string) {
	const view = show('sign-in');
	const github = view.querySelector<HTMLAnchorElement>('[data-github]')!;
	github.href = `/shop/auth/github?next=${encodeURIComponent(next)}`;
	github.hidden = !me.github;
	const form = view.querySelector<HTMLFormElement>('[data-email]')!;
	form.hidden = !me.email;
	const error = new URLSearchParams(location.search).get('error');
	if (error) say(view, ERRORS[error] ?? ERRORS.github, true);
	if (!me.github && !me.email) say(view, "Signing in isn't open yet.");
	form.addEventListener('submit', async (e) => {
		e.preventDefault();
		const email = (form.elements.namedItem('email') as HTMLInputElement).value.trim();
		const button = form.querySelector('button')!;
		button.disabled = true;
		const a = await call('/sign-in/email', { email, next });
		button.disabled = false;
		if (a.status === 200) {
			form.hidden = true;
			github.hidden = true;
			say(view, `Sent. Open the link in the email to ${email}.`);
		} else {
			say(view, message(a), true);
		}
	});
}

// /shop/link?code=…: the code a loom shows, to link it to the person signed in.
async function link(me: Me) {
	const code = new URLSearchParams(location.search).get('code') ?? '';
	if (!me.signed_in) return signIn(me, `/shop/link?code=${encodeURIComponent(code)}`);
	const got = await call(`/me/link/${encodeURIComponent(code)}`);
	if (got.status !== 200) return say(show('gone'), message(got), got.status !== 404);
	const view = show('link');
	view.querySelector('[data-code]')!.textContent = String(got.body.shown ?? '');
	view.querySelector('[data-handle]')!.textContent = me.handle ?? '';
	const buttons = view.querySelector<HTMLElement>('[data-answer]')!;
	const ask = view.querySelector<HTMLElement>('[data-ask]')!;
	const done = (state: unknown) => {
		buttons.hidden = true;
		ask.hidden = true;
		say(view, state === 'linked' ? `Linked. Your loom can publish as ${me.handle}.` : 'Not linked.');
	};
	if (got.body.state !== 'waiting') return done(got.body.state);
	for (const [sel, answer] of [
		['[data-link]', 'link'],
		['[data-refuse]', 'refuse'],
	]) {
		view.querySelector<HTMLButtonElement>(sel)!.addEventListener('click', async () => {
			for (const b of buttons.querySelectorAll('button')) b.disabled = true;
			const a = await call(`/me/link/${encodeURIComponent(code)}`, { answer });
			if (a.status === 200) return done(a.body.state);
			for (const b of buttons.querySelectorAll('button')) b.disabled = false;
			say(view, message(a), true);
		});
	}
}

export async function shop() {
	const path = location.pathname.replace(/\/+$/, '');
	const got = await call('/me').catch(() => ({ status: 0, body: {} }) as Answer);
	const me = (got.status === 200 ? got.body : null) as Me | null;
	account(me);
	if (!me) return say(show('gone'), message(got), true);
	if (path === '/shop/sign-in') {
		const next = new URLSearchParams(location.search).get('next') ?? '/shop/account';
		if (me.signed_in) return location.replace(next.startsWith('/shop') ? next : '/shop/account');
		return signIn(me, next);
	}
	if (path === '/shop/link') return link(me);
	if (path === '/shop') {
		const { browsePage } = await import('./shop-browse');
		const failed = await browsePage(show('browse'));
		if (failed) return say(show('gone'), failed, true);
		document.querySelector('.wrap.shop')?.classList.add('wide');
		return;
	}
	if (path === '/shop/account') {
		if (!me.signed_in) return signIn(me, '/shop/account');
		const { accountPage } = await import('./shop-browse');
		document.querySelector('.wrap.shop')?.classList.add('wide');
		return accountPage(show('account'), me);
	}
	if (path === '/shop/admin') {
		if (!me.signed_in) return signIn(me, '/shop/admin');
		if (!me.admin) return say(show('gone'), "This page is the shop's admins'.");
		const { admin } = await import('./shop-admin');
		return admin(show('admin'), me.handle ?? '');
	}
	const parts = path.split('/').slice(2);
	// An author's page: /shop/AUTHOR.
	if (parts.length === 1 && /^[a-z0-9-]+$/.test(parts[0])) {
		const { authorPage } = await import('./shop-browse');
		const failed = await authorPage(show('author'), parts[0]);
		if (failed) return say(show('gone'), failed);
		document.querySelector('.wrap.shop')?.classList.add('wide');
		return;
	}
	// A package's page: /shop/AUTHOR/NAME.
	if (parts.length === 2 && parts.every((p) => /^[a-z0-9-]+$/.test(p))) {
		const { packagePage } = await import('./shop-package');
		const failed = await packagePage(document.querySelector<HTMLElement>('[data-view="package"]')!, parts.join('/'));
		if (failed) return say(show('gone'), failed);
		document.querySelector('.wrap.shop')?.classList.add('wide');
		show('package').dispatchEvent(new Event('shown'));
		return;
	}
	say(show('gone'), "There's no page here yet.");
}
