// llms.txt's top, then every user guide in site/docs in one file, for AI assistants that read a
// whole site's docs at once.
import { full } from '../lib/llms.mjs';

export async function GET() {
	return new Response(await full(), { headers: { 'Content-Type': 'text/plain; charset=utf-8' } });
}
