import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));
vi.mock('#lib/api/seller.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/seller.ts')>()),
	getStrikes: vi.fn(),
	submitAppeal: vi.fn()
}));
import * as api from '#lib/api/seller.ts';
import { ApiError } from '#lib/api/client.ts';
import Page from './+page.svelte';

const item = (id: string) => ({
	id,
	code: 'SELLER_TIMEOUT',
	reason: null,
	points: 1,
	order_id: null,
	created_at: '2026-12-01T03:00:00Z',
	expires_at: '2027-03-01T03:00:00Z',
	active: true
});
const sum = (n: number, warning: boolean) => ({
	items: Array.from({ length: n }, (_, i) => item(`s${i}`)),
	active_in_window: n,
	warn_threshold: 3,
	suspend_threshold: 5,
	warning
});

beforeEach(() => vi.resetAllMocks());

describe('halaman strike penjual', () => {
	it('menampilkan tabel dan banner peringatan pada ambang', async () => {
		vi.mocked(api.getStrikes).mockResolvedValue(sum(3, true));
		render(Page);
		expect((await screen.findAllByTestId('strike-row')).length).toBe(3);
		expect(screen.getByTestId('strikes-warning-banner').textContent).toContain(
			'Satu strike lagi menangguhkan toko Anda'
		);
	});
	it('tanpa strike: keadaan kosong, tanpa banner', async () => {
		vi.mocked(api.getStrikes).mockResolvedValue(sum(0, false));
		render(Page);
		expect((await screen.findByTestId('strikes-empty')).textContent?.trim()).toBe(
			'Belum ada strike'
		);
		expect(screen.queryByTestId('strikes-warning-banner')).toBeNull();
	});
	it('mengirim banding dengan alasan', async () => {
		vi.mocked(api.getStrikes).mockResolvedValue(sum(1, false));
		vi.mocked(api.submitAppeal).mockResolvedValue({ id: 'a', status: 'OPEN' });
		render(Page);
		await fireEvent.click(await screen.findByTestId('strike-appeal-link'));
		await fireEvent.input(screen.getByLabelText('Alasan banding'), {
			target: { value: 'Mohon tinjau' }
		});
		await fireEvent.click(screen.getByRole('button', { name: 'Kirim banding' }));
		expect(await screen.findByTestId('appeal-done')).toBeTruthy();
		expect(api.submitAppeal).toHaveBeenCalledWith('Mohon tinjau');
	});
	it('menampilkan error server', async () => {
		vi.mocked(api.getStrikes).mockRejectedValue(new Error('gagal'));
		render(Page);
		expect(await screen.findByRole('alert')).toBeTruthy();
	});
	it('menolak sesi admin (tanpa token penjual) dengan pesan penolakan', async () => {
		localStorage.setItem('ddk_admin_role', 'OPS_ADMIN');
		vi.mocked(api.getStrikes).mockRejectedValue(new ApiError(401, 'UNAUTHENTICATED', 'x'));
		render(Page);
		expect((await screen.findByTestId('strikes-forbidden')).textContent).toBe(
			'Anda tidak berhak mengakses halaman ini.'
		);
		localStorage.removeItem('ddk_admin_role');
	});
});
