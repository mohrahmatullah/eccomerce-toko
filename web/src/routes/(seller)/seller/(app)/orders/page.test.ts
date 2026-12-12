import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';

vi.mock('#lib/api/seller.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/seller.ts')>()),
	listOrders: vi.fn(),
	acceptOrder: vi.fn(),
	exportOrdersCsv: vi.fn()
}));
import * as api from '#lib/api/seller.ts';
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
});
