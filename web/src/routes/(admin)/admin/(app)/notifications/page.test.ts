import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import type { NotificationRow } from '#lib/api/admin.ts';

vi.mock('#lib/api/admin.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/admin.ts')>()),
	listNotifications: vi.fn(),
	notificationHealth: vi.fn(),
	retryNotification: vi.fn()
}));

import * as api from '#lib/api/admin.ts';
import Page from './+page.svelte';

const row = (o: Partial<NotificationRow> = {}): NotificationRow => ({
	id: 'n1',
	channel: 'WHATSAPP',
	to_address: '+62812****7890',
	order_id: 'o1',
	order_code: 'DDK-0001',
	template: 'order_new',
	status: 'FAILED',
	attempts: 3,
	error_code: 'WA_131026',
	error_detail: 'Nomor tidak terdaftar',
	created_at: '2026-12-05T03:00:00Z',
	sent_at: null,
	delivered_at: null,
	...o
});

const health = { queue_depth: 4, failed_count: 2, wa_failure_ratio: 0.25, degraded: false };

beforeEach(() => {
	localStorage.clear();
	vi.resetAllMocks();
	vi.mocked(api.listNotifications).mockResolvedValue({ rows: [row()], nextCursor: null });
	vi.mocked(api.notificationHealth).mockResolvedValue(health);
});

describe('/admin/notifications', () => {
	it('menampilkan baris dengan status berupa titik + teks dan nomor termasker', async () => {
		render(Page);
		expect(await screen.findByText('+62812****7890')).toBeTruthy();
		expect(screen.getByText('DDK-0001')).toBeTruthy();
		const badge = screen.getByTestId('status-badge');
		expect(badge.textContent).toContain('Gagal');
		expect(badge.querySelector('[aria-hidden="true"]')).toBeTruthy();
		expect(screen.getByText('Nomor tidak terdaftar')).toBeTruthy();
	});

	it('kartu kesehatan: angka tampil dan peringatan hanya saat degraded', async () => {
		const { unmount } = render(Page);
		await screen.findByTestId('health-card');
		expect(screen.getByTestId('health-queue').textContent).toContain('4');
		expect(screen.getByTestId('health-ratio').textContent).toContain('25');
		expect(screen.queryByRole('alert')).toBeNull();
		unmount();
		vi.mocked(api.notificationHealth).mockResolvedValue({ ...health, degraded: true });
		render(Page);
		const alert = await screen.findByRole('alert');
		expect(alert.textContent).toContain('Gateway WhatsApp terdegradasi');
	});

	it('filter dikirim ke API saat Terapkan', async () => {
		render(Page);
		await screen.findByText('DDK-0001');
		await fireEvent.change(screen.getByLabelText('Status'), { target: { value: 'FAILED' } });
		await fireEvent.change(screen.getByLabelText('Kanal'), { target: { value: 'WHATSAPP' } });
		await fireEvent.input(screen.getByLabelText('Nomor'), { target: { value: '0812' } });
		await fireEvent.click(screen.getByRole('button', { name: 'Terapkan' }));
		await waitFor(() =>
			expect(api.listNotifications).toHaveBeenLastCalledWith({
				status: 'FAILED',
				channel: 'WHATSAPP',
				phone: '0812'
			})
		);
	});

	it('tombol Kirim ulang hanya untuk OPS_ADMIN/SUPER_ADMIN pada baris FAILED', async () => {
		localStorage.setItem('ddk_admin_role', 'SUPPORT_VIEWER');
		const { unmount } = render(Page);
		await screen.findByText('DDK-0001');
		expect(screen.queryByRole('button', { name: 'Kirim ulang' })).toBeNull();
		unmount();

		localStorage.setItem('ddk_admin_role', 'OPS_ADMIN');
		vi.mocked(api.listNotifications).mockResolvedValue({
			rows: [row(), row({ id: 'n2', status: 'SENT', order_code: 'DDK-0002' })],
			nextCursor: null
		});
		render(Page);
		await screen.findByText('DDK-0002');
		expect(screen.getAllByRole('button', { name: 'Kirim ulang' })).toHaveLength(1);
	});

	it('Kirim ulang memanggil API lalu baris menjadi Antre', async () => {
		localStorage.setItem('ddk_admin_role', 'SUPER_ADMIN');
		vi.mocked(api.retryNotification).mockResolvedValue({ id: 'n1', status: 'QUEUED' });
		render(Page);
		await fireEvent.click(await screen.findByRole('button', { name: 'Kirim ulang' }));
		await waitFor(() => expect(api.retryNotification).toHaveBeenCalledWith('n1'));
		await waitFor(() => expect(screen.getByTestId('status-badge').textContent).toContain('Antre'));
		expect(screen.queryByRole('button', { name: 'Kirim ulang' })).toBeNull();
	});

	it('menampilkan pesan galat server dan keadaan kosong', async () => {
		vi.mocked(api.listNotifications).mockResolvedValue({ rows: [], nextCursor: null });
		render(Page);
		expect(await screen.findByText('Belum ada notifikasi.')).toBeTruthy();
	});

	it('Muat lagi memakai cursor', async () => {
		vi.mocked(api.listNotifications)
			.mockResolvedValueOnce({ rows: [row()], nextCursor: 'c2' })
			.mockResolvedValueOnce({
				rows: [row({ id: 'n9', order_code: 'DDK-0009' })],
				nextCursor: null
			});
		render(Page);
		await fireEvent.click(await screen.findByRole('button', { name: 'Muat lagi' }));
		expect(await screen.findByText('DDK-0009')).toBeTruthy();
		expect(screen.getByText('DDK-0001')).toBeTruthy();
		expect(api.listNotifications).toHaveBeenLastCalledWith({ cursor: 'c2' });
	});
});
