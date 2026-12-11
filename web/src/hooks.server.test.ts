import { describe, expect, it } from 'vitest';
import { adminCsp, newNonce, withNonce } from '#lib/server/csp.ts';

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
