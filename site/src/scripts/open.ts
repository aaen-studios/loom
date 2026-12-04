// The loom:// link an Open in loom address stands for (src/pages/open.astro): its
// fragment `#c=CONVERSATION&i=INSTANCE` as `loom://chat/CONVERSATION?i=INSTANCE`,
// or null when it isn't one. INSTANCE is 16 hex characters of the SHA-256 of the
// instance's public key (server/chats.calx, `instance_print`).
export function openLink(hash: string): string | null {
	const params = new URLSearchParams(hash.replace(/^#/, ''));
	const c = params.get('c') ?? '';
	const i = params.get('i') ?? '';
	if (!/^[a-z]+_[0-9]+$/.test(c) || !/^[0-9a-f]{16}$/.test(i)) return null;
	return `loom://chat/${c}?i=${i}`;
}
