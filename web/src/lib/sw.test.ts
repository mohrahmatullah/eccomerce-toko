import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

// Memuat static/sw.js dengan `self` palsu untuk menguji strategi cache tanpa browser.
const src = readFileSync(resolve(__dirname, '../../static/sw.js'), 'utf8');
const listeners: Record<string, (e: unknown) => void> = {};
const fakeSelf = {
	addEventListener: (t: string, f: (e: unknown) => void) => (listeners[t] = f),
	location: { origin: 'https://app.test' }
};
const api = new Function(
	'self',
	'caches',
	'fetch',
	`${src}\nreturn { shouldHandle, strategyFor };`
)(fakeSelf, {}, () => undefined) as {
	shouldHandle: (r: { method: string; url: string }, o: string) => boolean;
	strategyFor: (r: { mode: string }) => string;
};
const O = 'https://app.test';

describe('service worker', () => {
	it('hanya menangani GET same-origin non-API', () => {
		expect(api.shouldHandle({ method: 'GET', url: `${O}/` }, O)).toBe(true);
		expect(api.shouldHandle({ method: 'GET', url: `${O}/_app/x.js` }, O)).toBe(true);
		expect(api.shouldHandle({ method: 'POST', url: `${O}/` }, O)).toBe(false);
		expect(api.shouldHandle({ method: 'GET', url: `${O}/api/v1/seller/dashboard` }, O)).toBe(false);
		expect(api.shouldHandle({ method: 'GET', url: 'https://cdn.example/x.js' }, O)).toBe(false);
	});
	it('navigasi network-first, aset cache-first', () => {
		expect(api.strategyFor({ mode: 'navigate' })).toBe('network-first');
		expect(api.strategyFor({ mode: 'no-cors' })).toBe('cache-first');
	});
	it('mendaftarkan install, activate dan fetch', () => {
		expect(Object.keys(listeners).sort()).toEqual(['activate', 'fetch', 'install']);
	});
});
