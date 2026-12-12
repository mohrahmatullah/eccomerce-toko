import { createRawSnippet } from 'svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, within } from '@testing-library/svelte';
import AdminShell from './AdminShell.svelte';

const children = createRawSnippet(() => ({ render: () => '<p>isi admin</p>' }));
const show = (role = 'SUPER_ADMIN', pathname = '/admin/orders', onsignout = vi.fn()) =>
	render(AdminShell, { role, name: 'Rina', pathname, onsignout, children });
beforeEach(() => localStorage.clear());

describe('AdminShell', () => {
	it('lewati ke konten, main#konten, nama dan peran, breadcrumb', () => {
		show();
		expect(screen.getByRole('link', { name: 'Lewati ke konten' })).toBeTruthy();
		const main = screen.getByRole('main');
		expect(main.id).toBe('konten');
		expect(within(main).getByText('isi admin')).toBeTruthy();
		expect(screen.getByTestId('admin-user').textContent).toContain('Rina');
		expect(screen.getByTestId('breadcrumb').textContent).toContain('Pesanan');
	});
	it('sidebar hanya mulai 1024 px; tombol menu hanya di bawah itu', () => {
		show();
		expect(screen.getByTestId('admin-sidebar').className).toContain('lg:flex');
		expect(screen.getByTestId('admin-sidebar').className).toContain('hidden');
		expect(screen.getByTestId('admin-menu').className).toContain('lg:hidden');
	});
	it('menu mengikuti peran dan item aktif ber-aria-current', () => {
		show('OPS_ADMIN', '/admin/stores');
		expect(screen.queryByTestId('nav-settings')).toBeNull();
		expect(screen.getByTestId('nav-stores').getAttribute('aria-current')).toBe('page');
		expect(screen.getByTestId('nav-orders').getAttribute('aria-current')).toBeNull();
	});
	it('rail: tombol ciutkan menyembunyikan label (tetap dapat dibaca), disimpan, dan dipulihkan', async () => {
		const first = show();
		const toggle = screen.getByTestId('admin-rail-toggle');
		expect(toggle.getAttribute('aria-expanded')).toBe('true');
		await fireEvent.click(toggle);
		expect(toggle.getAttribute('aria-expanded')).toBe('false');
		expect(screen.getByTestId('admin-sidebar').className).toContain('w-rail');
		expect(screen.getByTestId('nav-orders').getAttribute('aria-label')).toBe('Pesanan');
		expect(localStorage.getItem('ddk_admin_rail')).toBe('1');
		first.unmount();
		show();
		await vi.waitFor(() =>
			expect(screen.getByTestId('admin-rail-toggle').getAttribute('aria-expanded')).toBe('false')
		);
	});
	it('localStorage rusak tidak menjatuhkan shell', async () => {
		const spy = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
			throw new Error('blocked');
		});
		show();
		await fireEvent.click(screen.getByTestId('admin-rail-toggle'));
		expect(screen.getByTestId('admin-rail-toggle').getAttribute('aria-expanded')).toBe('false');
		spy.mockRestore();
	});
	it('drawer: tombol menu membuka dialog berisi menu; memilih tautan menutupnya', async () => {
		show();
		const dlg = document.querySelector('dialog')!;
		expect(dlg.hasAttribute('open')).toBe(false);
		await fireEvent.click(screen.getByTestId('admin-menu'));
		expect(dlg.hasAttribute('open')).toBe(true);
		expect(dlg.getAttribute('aria-label')).toBe('Menu admin');
		await fireEvent.click(within(dlg).getByTestId('dnav-orders'));
		expect(dlg.hasAttribute('open')).toBe(false);
	});
	it('Keluar memanggil onsignout', async () => {
		const out = vi.fn();
		show('SUPER_ADMIN', '/admin/orders', out);
		await fireEvent.click(screen.getByTestId('admin-logout'));
		expect(out).toHaveBeenCalled();
	});
});
