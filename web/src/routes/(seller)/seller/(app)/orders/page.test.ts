import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';

vi.mock('#lib/api/seller.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/seller.ts')>()),
	listOrders: vi.fn(),
	acceptOrder: vi.fn(),
	exportOrdersCsv: vi.fn()
}));
import * as api from '#lib/api/seller.ts';
import { ApiError } from '#lib/api/client.ts';
import Page from './+page.svelte';

const row = {
	id: 'o1',
	order_code: 'DDK-1',
	short_code: 'ab',
	status: 'PENDING_SELLER',
	version: 3,
	total_amount: 20000,
	items_count: 1,
	distance_m: 500,
	expires_at: null,
	created_at: '2026-12-06T00:00:00Z',
	is_final: false
};

beforeEach(() => {
	vi.resetAllMocks();
	vi.mocked(api.listOrders).mockResolvedValue({ rows: [row], nextCursor: null });
	vi.mocked(api.acceptOrder).mockResolvedValue({});
});

describe('daftar pesanan penjual', () => {
	it('menampilkan pesanan dan menerima dengan versi terbaru', async () => {
		render(Page);
		expect(await screen.findByText('DDK-1')).toBeTruthy();
		await fireEvent.click(screen.getByTestId('order-accept'));
		expect(api.acceptOrder).toHaveBeenCalledWith('o1', 3);
	});
	it('menampilkan pesan error server', async () => {
		vi.mocked(api.listOrders).mockRejectedValue(new Error('gagal'));
		render(Page);
		expect(await screen.findByRole('alert')).toBeTruthy();
	});
	it('memuat: kerangka role=status; kosong: keadaan kosong dengan saran', async () => {
		vi.mocked(api.listOrders).mockResolvedValue({ rows: [], nextCursor: null });
		render(Page);
		expect(screen.getByRole('status').textContent).toContain('Memuat…');
		expect(await screen.findByTestId('orders-empty')).toBeTruthy();
		expect(screen.getByText(/Ubah filter status/)).toBeTruthy();
	});
	it('tab status: Menunggu aktif awal dan memilih tab lain memuat ulang dengan status itu', async () => {
		render(Page);
		await screen.findByText('DDK-1');
		expect(screen.getByRole('tab', { name: 'Menunggu' }).getAttribute('aria-selected')).toBe(
			'true'
		);
		await fireEvent.click(screen.getByRole('tab', { name: 'Selesai' }));
		expect(api.listOrders).toHaveBeenLastCalledWith({ status: 'COMPLETED' });
		await fireEvent.click(screen.getByRole('tab', { name: 'Semua' }));
		expect(api.listOrders).toHaveBeenLastCalledWith({ status: undefined });
	});
	it('Terima di daftar berwarna hijau (bukan oranye)', async () => {
		render(Page);
		const btn = await screen.findByTestId('order-accept');
		expect(btn.className).toContain('bg-primary');
		expect(btn.className).not.toContain('bg-accent');
	});
	it('galat: pesan server apa adanya, data lama tetap, Coba lagi memuat ulang', async () => {
		render(Page);
		await screen.findByText('DDK-1');
		vi.mocked(api.listOrders).mockRejectedValueOnce(
			new ApiError(503, 'UNAVAILABLE', 'Server sibuk (503).')
		);
		await fireEvent.click(screen.getByRole('tab', { name: 'Semua' }));
		expect((await screen.findByRole('alert')).textContent).toContain('Server sibuk (503).');
		expect(screen.getByText('DDK-1')).toBeTruthy();
		await fireEvent.click(screen.getByRole('button', { name: 'Coba lagi' }));
		await vi.waitFor(() => expect(screen.queryByRole('alert')).toBeNull());
	});
});
