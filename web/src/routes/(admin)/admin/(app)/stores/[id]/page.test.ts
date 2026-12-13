import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import type { StoreDetail } from '#lib/api/admin.ts';

vi.mock('$app/state', () => ({ page: { params: { id: 'toko-1' } } }));
vi.mock('#lib/api/admin.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/admin.ts')>()),
	getStore: vi.fn(),
	decideStore: vi.fn(),
	decideStoreLocation: vi.fn(),
	kycDocumentUrl: vi.fn()
}));

import * as api from '#lib/api/admin.ts';
import Page from './+page.svelte';

const store: StoreDetail = {
	id: 'toko-1',
	name: 'Warung Bu Sri',
	status: 'PENDING_REVIEW',
	status_reason: null,
	ktp_last4: '0001',
	delivery_radius_m: 1500,
	documents: [{ doc_type: 'KTP', media_id: 'm1' }]
};

beforeEach(() => {
	localStorage.clear();
	localStorage.setItem('ddk_admin_role', 'OPS_ADMIN');
	vi.resetAllMocks();
	vi.mocked(api.getStore).mockResolvedValue(store);
});

describe('detail toko admin', () => {
	it('menampilkan hanya 4 digit terakhir KTP', async () => {
		render(Page);
		expect((await screen.findByTestId('ktp-last4')).textContent).toContain('0001');
		expect(screen.getByTestId('ktp-last4').textContent).not.toMatch(/\d{5,}/);
	});

	it('tolak tanpa alasan ditahan di klien dan tidak memanggil API', async () => {
		render(Page);
		await fireEvent.click(await screen.findByTestId('decide-reject'));
		expect(await screen.findByText('Alasan wajib diisi.')).toBeTruthy();
		expect(api.decideStore).not.toHaveBeenCalled();
	});

	it('setujui memanggil API lalu memuat ulang', async () => {
		vi.mocked(api.decideStore).mockResolvedValue({ id: 'toko-1', status: 'ACTIVE' });
		render(Page);
		await fireEvent.click(await screen.findByTestId('decide-approve'));
		await waitFor(() =>
			expect(api.decideStore).toHaveBeenCalledWith('toko-1', 'approve', undefined)
		);
		await waitFor(() => expect(api.getStore).toHaveBeenCalledTimes(2));
	});

	it('peran hanya-lihat tidak melihat tombol keputusan', async () => {
		localStorage.setItem('ddk_admin_role', 'SUPPORT_VIEWER');
		render(Page);
		expect(await screen.findByTestId('read-only')).toBeTruthy();
		expect(screen.queryByTestId('decide-approve')).toBeNull();
	});

	it('peran hanya-lihat tidak melihat baris KTP maupun bagian dokumen KYC', async () => {
		localStorage.setItem('ddk_admin_role', 'SUPPORT_VIEWER');
		vi.mocked(api.getStore).mockResolvedValue({ ...store, ktp_last4: null, documents: [] });
		render(Page);
		expect(await screen.findByTestId('read-only')).toBeTruthy();
		expect(screen.queryByTestId('ktp-last4')).toBeNull();
		expect(screen.queryByText('Dokumen KYC')).toBeNull();
	});

	it('dokumen KYC dibuka lewat URL bertanda tangan saat diklik', async () => {
		vi.mocked(api.kycDocumentUrl).mockResolvedValue({ url: 'https://s3.test/x', expires_in: 60 });
		const open = vi.spyOn(window, 'open').mockReturnValue(null);
		render(Page);
		await fireEvent.click(await screen.findByTestId('doc-KTP'));
		await waitFor(() =>
			expect(open).toHaveBeenCalledWith('https://s3.test/x', '_blank', 'noopener,noreferrer')
		);
	});
});
