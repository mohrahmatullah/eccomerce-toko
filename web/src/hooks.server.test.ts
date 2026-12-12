import { describe, expect, it } from 'vitest';
import { adminCsp, newNonce, securityHeaders, withNonce } from '#lib/server/csp.ts';

describe('CSP admin', () => {
	it('nonce acak dan tidak berulang', () => {
		expect(newNonce()).not.toBe(newNonce());
		expect(newNonce().length).toBeGreaterThanOrEqual(16);
	});
	it('script hanya dari self atau nonce; tanpa unsafe-inline/eval untuk script', () => {
		const csp = adminCsp('abc');
		const script = csp.split('; ').find((d) => d.startsWith('script-src'))!;
		expect(script).toBe("script-src 'self' 'nonce-abc'");
		expect(script).not.toContain('unsafe');
		expect(csp).toContain("frame-ancestors 'none'");
		expect(csp).toContain("object-src 'none'");
	});
	it('setiap tag script diberi nonce', () => {
		const out = withNonce('<script>a()</script><script type="module" src="/x.js"></script>', 'n1');
		expect(out.match(/<script nonce="n1"/g)).toHaveLength(2);
	});
});

describe('header keamanan', () => {
	const hdr = (path: string) => securityHeaders(path, 'n1');
	it('semua rute: nosniff, referrer policy, tidak boleh di-frame', () => {
		for (const p of ['/', '/o/ABC', '/seller/orders', '/admin/orders', '/halaman-lain']) {
			const h = hdr(p);
			expect(h['X-Content-Type-Options'], p).toBe('nosniff');
			expect(h['Referrer-Policy'], p).toBe('strict-origin-when-cross-origin');
			expect(h['Content-Security-Policy'], p).toContain("frame-ancestors 'none'");
		}
	});
	it('/seller dan /admin mendapat CSP ber-nonce penuh', () => {
		for (const p of ['/seller', '/seller/orders/DDK-1', '/admin', '/admin/login']) {
			const csp = hdr(p)['Content-Security-Policy'];
			expect(csp, p).toContain("script-src 'self' 'nonce-n1'");
			expect(csp, p).toContain("object-src 'none'");
		}
	});
	it('rute lain tidak dipaksa nonce (hanya frame-ancestors)', () => {
		expect(hdr('/')['Content-Security-Policy']).toBe("frame-ancestors 'none'");
	});
	it('awalan serupa tidak dianggap /seller atau /admin', () => {
		expect(hdr('/sellers')['Content-Security-Policy']).toBe("frame-ancestors 'none'");
		expect(hdr('/administrator')['Content-Security-Policy']).toBe("frame-ancestors 'none'");
	});
});
