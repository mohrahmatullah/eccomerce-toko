import type { RequestHandler } from './$types';
import { apiUrl } from '#lib/server/api.ts';
import { upstreamUrl } from '#lib/server/proxy-path.ts';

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
	const target = upstreamUrl(apiUrl(), params.path, url.search);
	if (!target) {
		return new Response(
			JSON.stringify({ error: { code: 'NOT_FOUND', message: 'Tidak ditemukan.' } }),
			{
				status: 404,
				headers: { 'content-type': 'application/json' }
			}
		);
	}
	const headers = new Headers();
	for (const name of FORWARD) {
		const v = request.headers.get(name);
		if (v) headers.set(name, v);
	}
	// Jangan percaya XFF kiriman klien: API mengambil elemen terakhirnya sebagai IP (limit per-IP, fraud),
	// jadi penyerang bisa memilih IP sendiri. Alamat berasal dari adapter-node (ADDRESS_HEADER/XFF_DEPTH).
	headers.set('x-forwarded-for', getClientAddress());
	const hasBody = !['GET', 'HEAD'].includes(request.method);
	const upstream = await fetch(target, {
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
