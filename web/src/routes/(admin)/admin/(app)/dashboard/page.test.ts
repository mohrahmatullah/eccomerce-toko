import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';

vi.mock('#lib/api/console.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/console.ts')>()),
	getSummary: vi.fn()
}));
import * as api from '#lib/api/console.ts';
import { ApiError } from '#lib/api/client.ts';
import Page from './+page.svelte';

beforeEach(() => vi.resetAllMocks());

const summary = {
	orders_today: 12,
	orders_active: 3,
	gmv_today: 1250000,
	cancel_rate_pct: 8.5,
	avg_seller_response_sec: 150,
	disputes_open: 2,
	disputes_sla_breached: 1,
	stores_pending: 4,
	wa_failed_24h: 0,
	gps_mock_incidents_24h: 1
};

describe('dasbor admin', () => {
	it('menampilkan kartu KPI dengan format id-ID dan peringatan SLA', async () => {
		vi.mocked(api.getSummary).mockResolvedValue(summary);
		render(Page);
		expect(await screen.findByText('Pesanan hari ini')).toBeTruthy();
		expect(screen.getByTestId('kpi-orders-today-value').textContent).toBe('12');
		expect(screen.getByTestId('kpi-gmv-value').textContent?.replace(/\s/g, ' ')).toBe(
			'Rp 1.250.000'
		);
		expect(screen.getByTestId('kpi-cancel-rate-value').textContent).toBe('8,5%');
		expect(screen.getByTestId('kpi-response-value').textContent).toBe('3 menit');
		expect(screen.getByTestId('kpi-disputes-alert').textContent).toContain('1 melewati batas SLA');
		expect(screen.queryByTestId('kpi-wa-failed-alert')).toBeNull();
	});
	it('galat API ditampilkan', async () => {
		vi.mocked(api.getSummary).mockRejectedValue(
			new ApiError(500, 'INTERNAL_ERROR', 'Terjadi kesalahan pada server.')
		);
		render(Page);
		expect((await screen.findByRole('alert')).textContent).toContain(
			'Terjadi kesalahan pada server.'
		);
	});
	it('memuat: kerangka; galat: Coba lagi memuat ulang', async () => {
		vi.mocked(api.getSummary).mockReturnValue(new Promise(() => undefined));
		const first = render(Page);
		expect(screen.getByRole('status').textContent).toContain('Memuat…');
		first.unmount();
		vi.mocked(api.getSummary).mockRejectedValueOnce(new ApiError(503, 'X', 'Server sibuk (503).'));
		render(Page);
		expect((await screen.findByRole('alert')).textContent).toContain('Server sibuk (503).');
		vi.mocked(api.getSummary).mockResolvedValue(summary);
		await fireEvent.click(screen.getByRole('button', { name: 'Coba lagi' }));
		expect(await screen.findByText('Pesanan hari ini')).toBeTruthy();
		expect(screen.queryByRole('alert')).toBeNull();
	});
	it('kartu admin memakai garis tipis, tanpa bayangan', async () => {
		vi.mocked(api.getSummary).mockResolvedValue(summary);
		render(Page);
		const card = await screen.findByTestId('kpi-orders-today');
		expect(card.className).toContain('border-border-admin');
		expect(card.className).not.toContain('shadow-card');
	});
});
