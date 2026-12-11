/** CSP ber-nonce untuk `/admin` (SEC-33 [DERIVED]): tanpa inline script selain yang bernonce. */
export const newNonce = (): string =>
	Buffer.from(crypto.getRandomValues(new Uint8Array(16))).toString('base64');

export function adminCsp(nonce: string): string {
	return [
		"default-src 'self'",
		`script-src 'self' 'nonce-${nonce}'`,
		"style-src 'self' 'unsafe-inline'",
		"img-src 'self' data: blob: https: http:",
		"connect-src 'self'",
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
