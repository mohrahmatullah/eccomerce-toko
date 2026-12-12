/** CSP ber-nonce untuk `/admin` (SEC-33 [DERIVED]): tanpa inline script selain yang bernonce. */
export const newNonce = (): string =>
	Buffer.from(crypto.getRandomValues(new Uint8Array(16))).toString('base64');

export function adminCsp(nonce: string, connectExtra = ''): string {
	return [
		"default-src 'self'",
		`script-src 'self' 'nonce-${nonce}'`,
		"style-src 'self' 'unsafe-inline'",
		"img-src 'self' data: blob: https: http:",
		`connect-src 'self'${connectExtra ? ` ${connectExtra}` : ''}`,
		"font-src 'self'",
		"object-src 'none'",
		"base-uri 'self'",
		"form-action 'self'",
		"frame-ancestors 'none'"
	].join('; ');
}

/** Beri nonce pada setiap `<script` di HTML yang dirender. */
export const withNonce = (html: string, nonce: string): string =>
	html.replaceAll('<script', `<script nonce="${nonce}"`);

/**
 * Origin storage untuk unggahan langsung (presigned POST; `UPLOAD_ORIGIN`, mis. `https://media.example.com`).
 * Hanya origin http(s) yang valid yang dipakai; nilai lain diabaikan agar env salah tidak menyisipkan direktif CSP.
 */
export function uploadOrigin(raw = process.env.UPLOAD_ORIGIN): string {
	if (!raw) return '';
	try {
		const u = new URL(raw);
		return u.protocol === 'https:' || u.protocol === 'http:' ? u.origin : '';
	} catch {
		return '';
	}
}

const scoped = (pathname: string): boolean =>
	['/admin', '/seller'].some((p) => pathname === p || pathname.startsWith(`${p}/`));

/**
 * Header keamanan untuk setiap respons. `/admin` dan `/seller` (token penjual ada di localStorage)
 * mendapat CSP ber-nonce penuh; rute lain minimal tidak boleh di-frame (anti-clickjacking).
 * HSTS diatur di edge (TLS berakhir di luar aplikasi ini).
 */
export function securityHeaders(pathname: string, nonce: string): Record<string, string> {
	return {
		'Content-Security-Policy': scoped(pathname)
			? adminCsp(nonce, pathname.startsWith('/seller') ? uploadOrigin() : '')
			: "frame-ancestors 'none'",
		'X-Content-Type-Options': 'nosniff',
		'Referrer-Policy': 'strict-origin-when-cross-origin'
	};
}

export const needsNonce = scoped;
