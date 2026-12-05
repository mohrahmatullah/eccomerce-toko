import type { RequestHandler } from './$types';
import { apiUrl } from '#lib/server/api.ts';

// Proxy same-origin ke API. Cookie sesi admin (HttpOnly, Secure, SameSite=Strict) harus
// jatuh ke origin web, jadi peramban tidak boleh memanggil API lintas-origin.
const FORWARD = [
	'content-type',
	'authorization',
	'cookie',
	'x-app-id',
	'x-app-version',
	'x-device-id',
	'x-csrf-token',
	'idempotency-key'
];

const handler: RequestHandler = async ({ request, params, url, getClientAddress }) => {
	const headers = new Headers();
	for (const name of FORWARD) {
		const v = request.headers.get(name);
		if (v) headers.set(name, v);
	}
	headers.set('x-forwarded-for', request.headers.get('x-forwarded-for') ?? getClientAddress());
	const hasBody = !['GET', 'HEAD'].includes(request.method);
	const upstream = await fetch(`${apiUrl()}/api/${params.path}${url.search}`, {
		method: request.method,
		headers,
		body: hasBody ? await request.arrayBuffer() : undefined,
		redirect: 'manual'
	});
	const out = new Headers();
	for (const name of ['content-type', 'x-request-id', 'retry-after']) {
		const v = upstream.headers.get(name);
		if (v) out.set(name, v);
	}
	for (const c of upstream.headers.getSetCookie()) out.append('set-cookie', c);
	return new Response(upstream.body, { status: upstream.status, headers: out });
};

export const GET = handler;
export const POST = handler;
export const PUT = handler;
export const PATCH = handler;
export const DELETE = handler;
