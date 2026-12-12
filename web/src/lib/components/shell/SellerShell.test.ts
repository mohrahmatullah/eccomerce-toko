import { createRawSnippet } from 'svelte';
import { describe, expect, it } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
import SellerShell from './SellerShell.svelte';

const children = createRawSnippet(() => ({ render: () => '<p>isi halaman</p>' }));
const show = (pathname: string) => render(SellerShell, { pathname, children });

describe('SellerShell', () => {
	it('lewati ke konten, main#konten, dan bilah atas dengan lonceng berlabel', () => {
		show('/seller/dashboard');
		expect(screen.getByRole('link', { name: 'Lewati ke konten' })).toBeTruthy();
		const main = screen.getByRole('main');
		expect(main.id).toBe('konten');
		expect(within(main).getByText('isi halaman')).toBeTruthy();
		const bell = screen.getByTestId('seller-bell');
		expect(bell.getAttribute('aria-label')).toBe('Notifikasi');
		expect(bell.getAttribute('href')).toBe('/seller/notifications');
	});
	it('bilah bawah lima tab dengan label dan tab aktif ber-aria-current', () => {
		show('/seller/orders/abc');
		const bar = screen.getByTestId('seller-tabbar');
		const links = within(bar).getAllByRole('link');
		expect(links).toHaveLength(5);
		expect(links.map((l) => l.textContent?.trim())).toEqual([
			'Beranda',
			'Pesanan',
			'Produk',
			'Toko',
			'Akun'
		]);
		expect(within(bar).getByRole('link', { name: 'Pesanan' }).getAttribute('aria-current')).toBe(
			'page'
		);
		expect(
			within(bar).getByRole('link', { name: 'Beranda' }).getAttribute('aria-current')
		).toBeNull();
	});
	it('bilah bawah disembunyikan mulai 768 px dan sidebar baru tampil mulai 768 px', () => {
		show('/seller/dashboard');
		expect(screen.getByTestId('seller-tabbar').className).toContain('md:hidden');
		expect(screen.getByTestId('seller-sidebar').className).toContain('md:flex');
		expect(screen.getByTestId('seller-sidebar').className).toContain('hidden');
	});
	it('sidebar memuat semua tujuan; Sengketa aktif sendiri, sedangkan tab Akun menyala di ponsel', () => {
		show('/seller/disputes');
		const side = screen.getByTestId('seller-sidebar');
		expect(within(side).getAllByRole('link').length).toBeGreaterThanOrEqual(8);
		expect(within(side).getByRole('link', { name: 'Sengketa' }).getAttribute('aria-current')).toBe(
			'page'
		);
		expect(
			within(screen.getByTestId('seller-tabbar'))
				.getByRole('link', { name: 'Akun' })
				.getAttribute('aria-current')
		).toBe('page');
	});
	it('target sentuh minimal 44 px pada tab dan lonceng', () => {
		show('/seller/dashboard');
		for (const a of within(screen.getByTestId('seller-tabbar')).getAllByRole('link'))
			expect(a.className).toContain('min-h-touch');
		expect(screen.getByTestId('seller-bell').className).toContain('min-h-touch');
	});
});
