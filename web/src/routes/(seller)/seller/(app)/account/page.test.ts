import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';

const goto = vi.fn();
vi.mock('$app/navigation', () => ({ goto: (...a: unknown[]) => goto(...a) }));
vi.mock('#lib/api/seller.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/seller.ts')>()),
	listSessions: vi.fn(),
	revokeSession: vi.fn(),
	logout: vi.fn()
}));
import * as api from '#lib/api/seller.ts';
import { ApiError } from '#lib/api/client.ts';
import Page from './+page.svelte';

const sess = (id: string, current = false) => ({
	id,
	platform: 'web',
	app_pkg: 'com.daridanke.seller',
	last_seen_at: '2026-12-06T03:00:00Z',
	current
});
beforeEach(() => {
	vi.resetAllMocks();
	vi.mocked(api.listSessions).mockResolvedValue([sess('a', true), sess('b')] as never);
});

describe('akun penjual', () => {
	it('hub tujuan: Sengketa, Strike, Notifikasi', async () => {
		render(Page);
		await screen.findAllByTestId('session-revoke-b');
		const hub = screen.getByTestId('account-hub');
		const hrefs = [...hub.querySelectorAll('a')].map((a) => a.getAttribute('href'));
		expect(hrefs).toEqual(['/seller/disputes', '/seller/strikes', '/seller/notifications']);
	});
	it('sesi: yang aktif ditandai titik + teks, yang lain bisa dicabut', async () => {
		vi.mocked(api.revokeSession).mockResolvedValue(undefined as never);
		render(Page);
		expect((await screen.findByTestId('session-list')).textContent).toContain('Sesi ini');
		await fireEvent.click(screen.getByTestId('session-revoke-b'));
		expect(api.revokeSession).toHaveBeenCalledWith('b');
	});
	it('Keluar bergaya bahaya, memanggil logout, lalu ke halaman masuk', async () => {
		render(Page);
		const out = await screen.findByTestId('seller-logout');
		expect(out.className).toContain('bg-danger');
		await fireEvent.click(out);
		expect(api.logout).toHaveBeenCalled();
		await vi.waitFor(() => expect(goto).toHaveBeenCalledWith('/seller/login'));
	});
	it('galat: pesan server dan Coba lagi', async () => {
		vi.mocked(api.listSessions).mockRejectedValueOnce(
			new ApiError(503, 'X', 'Server sibuk (503).')
		);
		render(Page);
		expect((await screen.findByRole('alert')).textContent).toContain('Server sibuk (503).');
		await fireEvent.click(screen.getByRole('button', { name: 'Coba lagi' }));
		expect(await screen.findByTestId('session-revoke-b')).toBeTruthy();
	});
});
