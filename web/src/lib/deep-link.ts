import { ApiError } from '#lib/api/client.ts';
import { messageOf } from '#lib/errors.ts';

/** Tautan WhatsApp `/o/{short_code}` (notifications-worker 4.4). Parameter `?token=` dsb. tidak pernah dibaca. */

const CODE = /^[A-Za-z0-9_-]{1,32}$/;
// Hanya path internal di bawah /seller/: tanpa query, fragmen, skema, atau segmen kosong/titik-titik.
const NEXT = /^\/seller\/[A-Za-z0-9._~-]+(\/[A-Za-z0-9._~-]+)*$/;

/** `next` dari URL login: dikembalikan hanya bila path internal `/seller/...`; selain itu null (cegah open redirect). */
export function safeNext(raw: string | null): string | null {
	if (!raw || !NEXT.test(raw) || raw.split('/').some((s) => s === '..')) return null;
	return raw;
}

export const orderPath = (shortCode: string) => `/seller/orders/${shortCode}`;

export const loginUrlFor = (shortCode: string) =>
	`/seller/login?next=${encodeURIComponent(orderPath(shortCode))}`;

export type DeepLinkOutcome =
	| { kind: 'redirect'; to: string }
	| { kind: 'not_found'; message: string }
	| { kind: 'error'; message: string };

export interface DeepLinkDeps {
	hasSession: () => boolean;
	resolveOrder: (shortCode: string) => Promise<{ order_id: string }>;
}

export async function resolveDeepLink(
	shortCode: string,
	deps: DeepLinkDeps
): Promise<DeepLinkOutcome> {
	const notFound: DeepLinkOutcome = { kind: 'not_found', message: 'Pesanan tidak ditemukan.' };
	if (!CODE.test(shortCode)) return notFound;
	const login: DeepLinkOutcome = { kind: 'redirect', to: loginUrlFor(shortCode) };
	if (!deps.hasSession()) return login;
	try {
		await deps.resolveOrder(shortCode);
		return { kind: 'redirect', to: orderPath(shortCode) };
	} catch (e) {
		if (e instanceof ApiError && e.status === 404) return notFound;
		if (e instanceof ApiError && e.status === 401) return login;
		return { kind: 'error', message: messageOf(e) };
	}
}
