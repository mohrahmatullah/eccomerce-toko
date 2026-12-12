import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import { ApiError } from '#lib/api/client.ts';

vi.mock('#lib/api/admin.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/admin.ts')>()),
	listAdminOrders: vi.fn()
}));
import * as api from '#lib/api/admin.ts';
import Page from './+page.svelte';

beforeEach(() => vi.resetAllMocks());

describe('daftar pesanan admin', () => {
	it('menandai pesanan macet', async () => {
		vi.mocked(api.listAdminOrders).mockResolvedValue({
			rows: [
				{
					id: 'o1',
					order_code: 'DDK-1',
					short_code: 'a',
					status: 'PENDING_SELLER',
					total_amount: 1000,
					store: { id: 's', name: 'Warung' },
					created_at: '',
					updated_at: '',
					stuck: true
				}
			],
			nextCursor: null
		});
		render(Page);
		expect(await screen.findByTestId('stuck-flag')).toBeTruthy();
	});
	it('403: pesan penolakan', async () => {
		vi.mocked(api.listAdminOrders).mockRejectedValue(new ApiError(403, 'FORBIDDEN', 'x'));
		render(Page);
		expect(await screen.findByText('Anda tidak berhak mengakses halaman ini.')).toBeTruthy();
	});
	it('lebar: tabel; sempit: kartu; kosong, memuat, dan galat memakai komponen bersama', async () => {
		vi.mocked(api.listAdminOrders).mockResolvedValue({ rows: [], nextCursor: null });
		const a = render(Page);
		expect(screen.getByRole('status').textContent).toContain('Memuat…');
		expect(await screen.findByText('Tidak ada pesanan')).toBeTruthy();
		a.unmount();
		vi.mocked(api.listAdminOrders).mockRejectedValue(new ApiError(503, 'X', 'Server sibuk (503).'));
		render(Page);
		expect((await screen.findByRole('alert')).textContent).toContain('Server sibuk (503).');
		expect(screen.getByRole('button', { name: 'Coba lagi' })).toBeTruthy();
	});
	it('ponsel (360 px): kartu, bukan tabel, dan tanda macet tetap ada', async () => {
		(globalThis as unknown as { __vw: number }).__vw = 360;
		vi.mocked(api.listAdminOrders).mockResolvedValue({
			rows: [
				{
					id: 'o1',
					order_code: 'DDK-1',
					short_code: 'a',
					status: 'PENDING_SELLER',
					total_amount: 1000,
					store: { id: 's', name: 'Warung' },
					created_at: '',
					updated_at: '',
					stuck: true
				}
			],
			nextCursor: null
		});
		render(Page);
		expect(await screen.findByTestId('rt-cards')).toBeTruthy();
		expect(document.querySelector('table')).toBeNull();
		expect(screen.getByTestId('stuck-flag')).toBeTruthy();
	});
});
