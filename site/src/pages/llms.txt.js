// loom.rip for AI assistants and search (the llms.txt convention): what loom is, and where the rest
// is. llms-full.txt has the same top and every guide after it.
import { short } from '../lib/llms.mjs';

export async function GET() {
	return new Response(await short(), { headers: { 'Content-Type': 'text/plain; charset=utf-8' } });
}
