import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));
vi.mock('#lib/api/seller.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/seller.ts')>()),
	getDashboard: vi.fn()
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
beforeEach(() => vi.resetAllMocks());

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
});
