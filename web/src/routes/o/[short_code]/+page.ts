import { redirect } from '@sveltejs/kit';
import { resolveDeepLink } from '#lib/deep-link.ts';
import { readTokens, resolveOrder } from '#lib/api/seller.ts';
import type { PageLoad } from './$types';

// Sesi penjual ada di localStorage (bukan cookie), jadi pemeriksaan dilakukan di peramban, bukan
// di +page.server.ts. Query (`?token=` dll.) tidak pernah dibaca atau diteruskan.
export const ssr = false;

export const load: PageLoad = async ({ params }) => {
	const r = await resolveDeepLink(params.short_code, {
		hasSession: () => readTokens() !== null,
		resolveOrder
	});
	if (r.kind === 'redirect') redirect(307, r.to);
	return { kind: r.kind, message: r.message };
};
