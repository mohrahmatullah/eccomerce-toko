import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';

const pageState = vi.hoisted(() => ({
	params: { id: 'b1' },
	data: { role: 'OPS_ADMIN' as string | null }
}));
vi.mock('$app/state', () => ({ page: pageState }));
vi.mock('#lib/api/console.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/console.ts')>()),
	getBuyer: vi.fn(),
	suspendBuyer: vi.fn()
}));
import * as api from '#lib/api/console.ts';
import { ApiError } from '#lib/api/client.ts';
import Page from './+page.svelte';

const detail = (over: object = {}) =>
	({
		id: 'b1',
		full_name: 'Budi',
		phone_e164: '+6281311111111',
		status: 'ACTIVE',
		trust: 'NEW',
		completed_orders: 0,
		created_at: '2026-12-01T00:00:00Z',
		status_reason: null,
		status_until: null,
		cod_blocked_until: null,
		blacklisted: false,
		devices: [],
		orders: [],
		strikes: [],
		disputes: [],
		...over
	}) as import('#lib/api/console.ts').BuyerDetail;

beforeEach(() => {
	vi.resetAllMocks();
	pageState.data.role = 'OPS_ADMIN';
});

describe('detail pembeli', () => {
	it('OPS menangguhkan dengan alasan; server menolak alasan kosong dengan pesan baku', async () => {
		vi.mocked(api.getBuyer)
			.mockResolvedValueOnce(detail())
			.mockResolvedValueOnce(detail({ status: 'SUSPENDED' }));
		vi.mocked(api.suspendBuyer)
			.mockRejectedValueOnce(new ApiError(400, 'VALIDATION_ERROR', 'Input tidak valid.'))
			.mockResolvedValueOnce({});
		render(Page);
		await fireEvent.click(await screen.findByTestId('buyer-suspend'));
		await fireEvent.click(screen.getByTestId('reason-confirm'));
		expect((await screen.findByTestId('reason-error')).textContent).toBe('Input tidak valid.');
		await fireEvent.input(screen.getByLabelText('Alasan (wajib)'), {
			target: { value: 'Penipuan' }
		});
		await fireEvent.click(screen.getByTestId('reason-confirm'));
		expect(api.suspendBuyer).toHaveBeenLastCalledWith('b1', 'Penipuan');
		expect((await screen.findByTestId('buyer-status')).textContent).toContain('Ditangguhkan');
	});
	it('SUPPORT_VIEWER tidak melihat tombol aksi', async () => {
		pageState.data.role = 'SUPPORT_VIEWER';
		vi.mocked(api.getBuyer).mockResolvedValue(
			detail({
				devices: [
					{
						id: 'd1',
						platform: 'android',
						app_pkg: 'x',
						is_blocked: false,
						first_seen_at: '2026-12-01T00:00:00Z',
						last_seen_at: '2026-12-01T00:00:00Z'
					}
				]
			})
		);
		render(Page);
		await screen.findByTestId('buyer-name');
		for (const t of ['buyer-actions', 'buyer-suspend', 'device-block', 'buyer-reset-strikes'])
			expect(screen.queryByTestId(t)).toBeNull();
	});
	it('Reset strike hanya untuk SUPER_ADMIN', async () => {
		vi.mocked(api.getBuyer).mockResolvedValue(detail());
		const ops = render(Page);
		await screen.findByTestId('buyer-name');
		expect(screen.queryByTestId('buyer-reset-strikes')).toBeNull();
		ops.unmount();
		pageState.data.role = 'SUPER_ADMIN';
		render(Page);
		expect(await screen.findByTestId('buyer-reset-strikes')).toBeTruthy();
	});
	it('403 dari API: penolakan akses', async () => {
		vi.mocked(api.getBuyer).mockRejectedValue(new ApiError(403, 'FORBIDDEN_ROLE', 'x'));
		render(Page);
		expect((await screen.findByRole('alert')).textContent).toContain(
			'Anda tidak memiliki izin untuk tindakan ini.'
		);
	});
});
