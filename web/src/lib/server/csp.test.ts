import { describe, expect, it } from 'vitest';
import { adminCsp, securityHeaders, uploadOrigin } from './csp.ts';

describe('uploadOrigin', () => {
	it('mengambil origin http(s) dan membuang path', () => {
		expect(uploadOrigin('https://media.example.com/bucket/x')).toBe('https://media.example.com');
		expect(uploadOrigin('http://localhost:9000')).toBe('http://localhost:9000');
	});
	it('mengabaikan nilai kosong, tidak valid, atau skema lain', () => {
		for (const v of [
			undefined,
			'',
			'bukan url',
			'javascript:alert(1)',
			'https://a.test; script-src *'
		])
			expect(uploadOrigin(v), String(v)).not.toContain(';');
		expect(uploadOrigin('ftp://x.test')).toBe('');
		expect(uploadOrigin('bukan url')).toBe('');
	});
});

describe('connect-src unggahan', () => {
	it('adminCsp menambahkan origin storage ke connect-src saja', () => {
		const csp = adminCsp('n', 'http://localhost:9000');
		expect(csp).toContain("connect-src 'self' http://localhost:9000");
		expect(adminCsp('n')).toContain("connect-src 'self';");
	});
	it('/seller memakai UPLOAD_ORIGIN, /admin tidak', () => {
		process.env.UPLOAD_ORIGIN = 'http://localhost:9000';
		expect(securityHeaders('/seller/store', 'n')['Content-Security-Policy']).toContain(
			"connect-src 'self' http://localhost:9000"
		);
		expect(securityHeaders('/admin/admins', 'n')['Content-Security-Policy']).toContain(
			"connect-src 'self';"
		);
		delete process.env.UPLOAD_ORIGIN;
	});
});
