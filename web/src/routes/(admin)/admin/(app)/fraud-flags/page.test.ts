import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import type { FraudFlagRow } from '#lib/api/admin.ts';

vi.mock('#lib/api/admin.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/admin.ts')>()),
	listFraudFlags: vi.fn()
}));

import * as api from '#lib/api/admin.ts';
import { ApiError } from '#lib/api/client.ts';
import Page from './+page.svelte';

const flag = (o: Partial<FraudFlagRow> = {}): FraudFlagRow => ({
	id: 'f1',
	kind: 'CANCEL_BURST_DEVICE',
	subject_type: 'DEVICE',
	subject_id: 'a1b2c3d4e5f60718293a4b5c6d7e8f90',
	detail: { cancels_24h: 6, accounts: 3 },
	status: 'OPEN',
	created_at: '2026-12-05T03:00:00Z',
	...o
});

beforeEach(() => {
	vi.resetAllMocks();
	vi.mocked(api.listFraudFlags).mockResolvedValue([flag()]);
});

describe('/admin/fraud-flags', () => {
	it('memuat flag OPEN secara bawaan dan menampilkan jenis, detail, status titik + teks', async () => {
		render(Page);
		await screen.findByTestId('flag-row');
		expect(screen.getAllByText('Pembatalan beruntun satu perangkat').length).toBeGreaterThan(0);
		expect(api.listFraudFlags).toHaveBeenCalledWith({ status: 'OPEN', kind: undefined });
		expect(screen.getByText('cancels_24h: 6, accounts: 3')).toBeTruthy();
		const badge = screen.getByTestId('status-badge');
		expect(badge.textContent).toContain('Terbuka');
		expect(badge.querySelector('[aria-hidden="true"]')).toBeTruthy();
	});

	it('subjek panjang dipendekkan tetapi utuh di title', async () => {
		render(Page);
		const el = await screen.findByTitle('a1b2c3d4e5f60718293a4b5c6d7e8f90');
		expect(el.textContent).toBe('a1b2c3d4…8f90');
	});

	it('filter status dan jenis dikirim ke API', async () => {
		render(Page);
		await screen.findByTestId('flag-row');
		await fireEvent.change(document.getElementById('f-status')!, { target: { value: 'REVIEWED' } });
		await fireEvent.change(document.getElementById('f-kind')!, {
			target: { value: 'MOCK_GPS_REPEAT' }
		});
		await fireEvent.click(screen.getByRole('button', { name: 'Terapkan' }));
		await waitFor(() =>
			expect(api.listFraudFlags).toHaveBeenLastCalledWith({
				status: 'REVIEWED',
				kind: 'MOCK_GPS_REPEAT'
			})
		);
	});

	it('jenis tak dikenal tetap tampil dengan kodenya; daftar kosong diberi pesan', async () => {
		vi.mocked(api.listFraudFlags).mockResolvedValue([flag({ kind: 'POLA_BARU', detail: {} })]);
		render(Page);
		expect((await screen.findAllByText('POLA_BARU')).length).toBeGreaterThan(0);
		vi.mocked(api.listFraudFlags).mockResolvedValue([]);
		await fireEvent.click(screen.getByRole('button', { name: 'Terapkan' }));
		expect(await screen.findByTestId('flags-empty')).toBeTruthy();
	});

	it('galat API (mis. 403) ditampilkan', async () => {
		vi.mocked(api.listFraudFlags).mockRejectedValue(
			new ApiError(403, 'FORBIDDEN_ROLE', 'Peran tidak diizinkan.')
		);
		render(Page);
		expect(await screen.findByTestId('flags-error')).toBeTruthy();
	});
});
