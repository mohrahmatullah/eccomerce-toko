import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));
vi.mock('#lib/api/seller.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/seller.ts')>()),
	getDashboard: vi.fn(),
	listOrders: vi.fn()
}));
import * as api from '#lib/api/seller.ts';
import { ApiError } from '#lib/api/client.ts';
import Page from './+page.svelte';

const base: api.Dashboard = {
	store_status: 'ACTIVE',
	orders_today: 3,
	cash_today: 30000,
	accept_rate: 80,
	rating: 4.5,
	active_strikes: 1,
	warnings: [],
	period: 'today'
};
beforeEach(() => {
	vi.resetAllMocks();
	vi.mocked(api.listOrders).mockResolvedValue({ rows: [], nextCursor: null });
});

describe('dasbor penjual', () => {
	it('menampilkan lima metrik', async () => {
		vi.mocked(api.getDashboard).mockResolvedValue(base);
		render(Page);
		expect((await screen.findByTestId('metric-orders')).textContent).toBe('3');
		expect(screen.getByTestId('metric-cash').textContent).toContain('30.000');
		expect(screen.getByTestId('metric-accept').textContent).toBe('80%');
		expect(screen.getByTestId('metric-rating').textContent?.trim()).toBe('4.5');
		expect(screen.getByTestId('metric-strikes').textContent).toBe('1');
	});
	it('nol saat penjual baru', async () => {
		vi.mocked(api.getDashboard).mockResolvedValue({
			...base,
			orders_today: 0,
			cash_today: 0,
			accept_rate: null,
			rating: null,
			active_strikes: 0
		});
		render(Page);
		expect((await screen.findByTestId('metric-orders')).textContent).toBe('0');
		expect(screen.getByTestId('metric-accept').textContent).toBe('–');
	});
	it('toko belum aktif: status verifikasi tanpa kartu metrik', async () => {
		vi.mocked(api.getDashboard).mockResolvedValue({ ...base, store_status: 'PENDING_REVIEW' });
		render(Page);
		expect((await screen.findByTestId('dashboard-status')).textContent).toContain('diverifikasi');
		expect(screen.queryByTestId('dashboard-metrics')).toBeNull();
	});
	it('menampilkan peringatan strike', async () => {
		vi.mocked(api.getDashboard).mockResolvedValue({
			...base,
			warnings: [{ code: 'STRIKE_WARNING', message: 'Satu strike lagi menangguhkan toko Anda' }]
		});
		render(Page);
		expect((await screen.findByTestId('dashboard-warning')).textContent).toContain(
			'Satu strike lagi'
		);
	});
	it('menolak sesi admin', async () => {
		localStorage.setItem('ddk_admin_role', 'OPS_ADMIN');
		vi.mocked(api.getDashboard).mockRejectedValue(new ApiError(401, 'UNAUTHENTICATED', 'x'));
		render(Page);
		expect((await screen.findByTestId('dashboard-forbidden')).textContent).toContain(
			'Sesi tidak berlaku'
		);
		localStorage.removeItem('ddk_admin_role');
	});
	it('memuat: kerangka role=status, bukan teks polos', async () => {
		vi.mocked(api.getDashboard).mockReturnValue(new Promise(() => undefined));
		render(Page);
		expect(screen.getByRole('status').textContent).toContain('Memuat…');
	});
	it('Perlu tindakan: pesanan menunggu dengan hitung mundur dan tautan ke daftar', async () => {
		vi.mocked(api.getDashboard).mockResolvedValue(base);
		vi.mocked(api.listOrders).mockResolvedValue({
			rows: [
				{
					id: 'o1',
					order_code: 'DDK-0001',
					short_code: 'a',
					status: 'PENDING_SELLER',
					version: 1,
					total_amount: 30000,
					items_count: 2,
					distance_m: 500,
					expires_at: new Date(Date.now() + 9 * 60_000).toISOString(),
					created_at: new Date().toISOString(),
					is_final: false
				}
			],
			nextCursor: null
		});
		render(Page);
		const todo = await screen.findByTestId('todo-orders');
		expect(todo.textContent).toContain('(1)');
		expect(todo.getAttribute('href')).toBe('/seller/orders');
		expect(screen.getByTestId('todo-countdown').textContent).toMatch(/Sisa 0\d:\d\d/);
	});
	it('tanpa pesanan menunggu: keadaan kosong, tanpa tombol', async () => {
		vi.mocked(api.getDashboard).mockResolvedValue(base);
		render(Page);
		expect(await screen.findByTestId('todo-empty')).toBeTruthy();
		expect(screen.queryByTestId('todo-orders')).toBeNull();
	});
	it('galat server: pesan apa adanya dan Coba lagi memuat ulang', async () => {
		vi.mocked(api.getDashboard).mockRejectedValueOnce(
			new ApiError(503, 'UNAVAILABLE', 'Server sibuk (503).')
		);
		render(Page);
		expect((await screen.findByRole('alert')).textContent).toContain('Server sibuk (503).');
		vi.mocked(api.getDashboard).mockResolvedValue(base);
		await fireEvent.click(screen.getByRole('button', { name: 'Coba lagi' }));
		expect((await screen.findByTestId('metric-orders')).textContent).toBe('3');
	});
});
