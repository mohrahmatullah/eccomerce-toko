import { describe, expect, it } from 'vitest';
import { upstreamUrl } from '#lib/server/proxy-path.ts';

const BASE = 'http://api.internal:8080';

describe('upstreamUrl', () => {
	it('meneruskan path normal di bawah /api/', () => {
		expect(upstreamUrl(BASE, 'v1/seller/orders', '?status=PENDING')).toBe(
			`${BASE}/api/v1/seller/orders?status=PENDING`
		);
	});
	it.each(['../metrics', '../../webhooks/whatsapp', 'v1/../../metrics', 'v1/..', '..', '.'])(
		'menolak segmen titik %s',
		(p) => {
			expect(upstreamUrl(BASE, p, '')).toBeNull();
		}
	);
	it.each(['v1\\..\\x', 'v1//orders', '/v1/orders', 'v1/%2e%2e/x', 'v1/a%2fb', 'v1/a\u0000b'])(
		'menolak karakter atau bentuk berbahaya %j',
		(p) => {
			expect(upstreamUrl(BASE, p, '')).toBeNull();
		}
	);
	it('hasil akhir selalu tetap di host dan prefix /api/', () => {
		const u = new URL(upstreamUrl(BASE, 'v1/health', '')!);
		expect(u.origin).toBe(BASE);
		expect(u.pathname.startsWith('/api/')).toBe(true);
	});
});
