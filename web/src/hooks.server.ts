import type { Handle } from '@sveltejs/kit/hooks';
import { apiUrl } from '#lib/server/api.ts';

const PUBLIC_ADMIN = ['/admin/login', '/admin/mfa'];

/** Sesi admin sah? Validasi ke API (`GET /me` dengan cookie), bukan sekadar cek keberadaan cookie. */
async function adminSessionValid(cookie: string | null, ip: string): Promise<boolean> {
	if (!cookie?.includes('ddk_admin=')) return false;
	const res = await fetch(`${apiUrl()}/api/v1/me`, {
		headers: { cookie, 'x-app-id': 'web-admin', 'x-app-version': '1.0.0', 'x-forwarded-for': ip }
	}).catch(() => null);
	return res?.ok ?? false;
}

export const handle: Handle = async ({ event, resolve }) => {
	const { pathname } = event.url;
	const guarded = pathname.startsWith('/admin') && !PUBLIC_ADMIN.includes(pathname);
	// Penolakan dirender oleh admin/+layout.server.ts (error() dari handle memakai error.html, bukan +error.svelte).
	event.locals.adminDenied =
		guarded &&
		!(await adminSessionValid(event.request.headers.get('cookie'), event.getClientAddress()));
	return resolve(event);
};
