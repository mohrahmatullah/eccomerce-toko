import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor } from '@testing-library/svelte';
import Page from './+page.svelte';

beforeEach(() => vi.stubGlobal('fetch', vi.fn()));
afterEach(() => vi.unstubAllGlobals());

describe('landing penjual', () => {
	it('menampilkan hero, keunggulan, langkah, FAQ, CTA dan tautan', async () => {
		vi.mocked(fetch).mockRejectedValue(new Error('offline'));
		render(Page);
		expect(screen.getByRole('heading', { level: 1 }).textContent).toContain(
			'Jualan ke tetangga sekitar, antar sendiri, terima tunai'
		);
		expect(screen.getByTestId('landing-perks').querySelectorAll('li')).toHaveLength(4);
		expect(screen.getByTestId('landing-steps').querySelectorAll('li')).toHaveLength(4);
		expect(screen.getByTestId('landing-faq')).toBeTruthy();
		expect(screen.getByTestId('landing-cta-register').getAttribute('href')).toBe(
			'/seller/register'
		);
		expect(screen.getByTestId('landing-cta-login').getAttribute('href')).toBe('/seller/login');
		expect(screen.getByTestId('landing-web-link').getAttribute('href')).toBe('/seller/login');
		expect(screen.getByTestId('landing-apk-link').textContent).toContain('Unduh APK Penjual');
		expect(document.head.querySelector('meta[property="og:title"]')).toBeTruthy();
		expect(document.head.querySelector('meta[name="description"]')).toBeTruthy();
	});

	it('menampilkan statistik dari API', async () => {
		vi.mocked(fetch).mockResolvedValue(
			new Response(JSON.stringify({ data: { active_stores: 1200, completed_orders: 34500 } }))
		);
		render(Page);
		await waitFor(() => expect(screen.getByTestId('landing-stats')).toBeTruthy());
		expect(screen.getByTestId('stat-stores').textContent).toContain('1.200');
		expect(screen.getByTestId('stat-orders').textContent).toContain('34.500');
	});

	it.each([
		['galat jaringan', () => Promise.reject(new Error('x'))],
		['503', () => Promise.resolve(new Response('{}', { status: 503 }))],
		['bentuk salah', () => Promise.resolve(new Response(JSON.stringify({ data: {} })))]
	])('menyembunyikan statistik tanpa galat saat %s', async (_n, impl) => {
		vi.mocked(fetch).mockImplementation(impl as () => Promise<Response>);
		render(Page);
		await new Promise((r) => setTimeout(r, 20));
		expect(screen.queryByTestId('landing-stats')).toBeNull();
		expect(screen.queryByRole('alert')).toBeNull();
	});
});
