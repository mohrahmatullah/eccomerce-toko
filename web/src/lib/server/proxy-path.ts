/**
 * URL upstream untuk proxy `/api/[...path]`. `params.path` sudah didekode SvelteKit (`..%2f` -> `../`),
 * dan `fetch` menormalkan `..`, jadi tanpa pemeriksaan ini permintaan bisa keluar dari prefix `/api/`
 * (mis. ke `/metrics` atau `/webhooks/whatsapp`). Bentuk yang meragukan ditolak, bukan dibersihkan.
 */
export function upstreamUrl(base: string, path: string, search: string): string | null {
	// eslint-disable-next-line no-control-regex
	if (!path || /[\\%?#\u0000-\u001f\u007f]/.test(path) || path.startsWith('/')) return null;
	if (path.split('/').some((s) => s === '' || s === '.' || s === '..')) return null;
	let url: URL;
	try {
		url = new URL(`${base}/api/${path}`);
	} catch {
		return null;
	}
	if (url.origin !== new URL(base).origin || !url.pathname.startsWith('/api/')) return null;
	return `${url.origin}${url.pathname}${search}`;
}
