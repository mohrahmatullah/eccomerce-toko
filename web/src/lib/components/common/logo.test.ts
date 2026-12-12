import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { render } from '@testing-library/svelte';
import Logo from './Logo.svelte';

/** Kontras WCAG 2.x (rumus luminans relatif). */
function lum(hex: string): number {
	const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
	const [r, g, b] = c.map((x) => (x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4));
	return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
const ratio = (a: string, b: string) => {
	const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
	return (hi + 0.05) / (lo + 0.05);
};

const LIGHT_BG = ['#FFFFFF', '#F6F9F7']; // surface, background
// Warna teks wordmark di logo.svg (latar terang) dan di logo-white.svg (pelat hijau tua sendiri).
const LIGHT_TEXT = ['#064E3B', '#475569', '#C2410C'];
const DARK_PLATE = '#064E3B';
const DARK_TEXT = ['#FFFFFF', '#A7F3D0', '#FDBA74'];

describe('kontras logo (WCAG AA)', () => {
	it('wordmark di latar terang >= 4.5:1, ikon pin >= 3:1', () => {
		for (const bg of LIGHT_BG) {
			for (const fg of LIGHT_TEXT) expect(ratio(fg, bg)).toBeGreaterThanOrEqual(4.5);
			expect(ratio('#047857', bg)).toBeGreaterThanOrEqual(3);
		}
	});

	it('varian putih di pelat hijau tua >= 4.5:1 (tidak bergantung latar halaman)', () => {
		for (const fg of DARK_TEXT) expect(ratio(fg, DARK_PLATE)).toBeGreaterThanOrEqual(4.5);
	});

	it('berkas statis memakai warna yang diuji di atas', () => {
		const light = readFileSync('static/logo.svg', 'utf8').toUpperCase();
		for (const c of ['#047857', ...LIGHT_TEXT]) expect(light).toContain(c);
		const white = readFileSync('static/logo-white.svg', 'utf8').toUpperCase();
		for (const c of [DARK_PLATE, ...DARK_TEXT]) expect(white).toContain(c);
	});

	it('manifest memakai ikon yang ada dan theme_color = primary', () => {
		const m = JSON.parse(readFileSync('static/manifest.webmanifest', 'utf8'));
		expect(m.theme_color).toBe('#047857');
		for (const i of m.icons) expect(() => readFileSync(`static${i.src}`)).not.toThrow();
	});
});

describe('Logo.svelte', () => {
	it('tone dark memakai varian putih', () => {
		const { container } = render(Logo, { tone: 'dark' });
		expect(container.querySelector('img')?.getAttribute('src')).toBe('/logo-white.svg');
	});
	it('default memakai logo hijau', () => {
		const { container } = render(Logo);
		expect(container.querySelector('img')?.getAttribute('src')).toBe('/logo.svg');
	});
});
