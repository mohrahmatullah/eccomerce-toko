import type { Handle } from '@sveltejs/kit/hooks';
import { apiUrl } from '#lib/server/api.ts';
import { needsNonce, newNonce, securityHeaders, withNonce } from '#lib/server/csp.ts';

const PUBLIC_ADMIN = ['/admin/login', '/admin/mfa'];

interface AdminSession {
	role: string | null;
	name: string | null;
}

/** Sesi admin sah? Validasi ke API (`GET /me` dengan cookie), bukan sekadar cek keberadaan cookie. */
async function adminSession(cookie: string | null, ip: string): Promise<AdminSession | null> {
	if (!cookie?.includes('ddk_admin=')) return null;
	const res = await fetch(`${apiUrl()}/api/v1/me`, {
		headers: { cookie, 'x-app-id': 'web-admin', 'x-app-version': '1.0.0', 'x-forwarded-for': ip }
	}).catch(() => null);
	if (!res?.ok) return null;
	const body = (await res.json().catch(() => ({}))) as {
		data?: { admin_role?: string; full_name?: string };
	};
	return { role: body.data?.admin_role ?? null, name: body.data?.full_name ?? null };
}

export const handle: Handle = async ({ event, resolve }) => {
	const { pathname } = event.url;
	const isAdmin = pathname === '/admin' || pathname.startsWith('/admin/');
	const guarded = isAdmin && !PUBLIC_ADMIN.includes(pathname);
	// Penolakan dirender oleh admin/+layout.server.ts (error() dari handle memakai error.html, bukan +error.svelte).
	const session = guarded
		? await adminSession(event.request.headers.get('cookie'), event.getClientAddress())
		: null;
	event.locals.adminDenied = guarded && !session;
	event.locals.adminRole = session?.role ?? null;
	event.locals.adminName = session?.name ?? null;
	const nonce = newNonce();
	const res = await resolve(
		event,
		needsNonce(pathname) ? { transformPageChunk: ({ html }) => withNonce(html, nonce) } : undefined
	);
	for (const [k, v] of Object.entries(securityHeaders(pathname, nonce))) res.headers.set(k, v);
	return res;
};
