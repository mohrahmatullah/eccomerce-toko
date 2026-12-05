import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));
vi.mock('#lib/api/seller.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/seller.ts')>()),
	getMyStore: vi.fn(),
	setOpen: vi.fn(),
	setRadius: vi.fn(),
	requestLocationChange: vi.fn()
}));

import * as api from '#lib/api/seller.ts';
import { ApiError } from '#lib/api/client.ts';
import Page from './+page.svelte';

const base = {
	id: 's1',
	name: 'Warung Bu Sri',
	status: 'ACTIVE' as const,
	status_reason: null,
	delivery_radius_m: 1500,
	open_manual: false,
	closed_until: null,
	open_effective: false,
	offline: false,
	location_pending: false
};

beforeEach(() => vi.resetAllMocks());

describe('toko saya', () => {
	it('toko menunggu tinjauan tidak menampilkan kontrol pengaturan', async () => {
		vi.mocked(api.getMyStore).mockResolvedValue({ ...base, status: 'PENDING_REVIEW' });
		render(Page);
		expect(await screen.findByTestId('store-pending')).toBeTruthy();
		expect(screen.queryByTestId('store-toggle-open')).toBeNull();
	});

	it('ditolak menampilkan alasan', async () => {
		vi.mocked(api.getMyStore).mockResolvedValue({
			...base,
			status: 'REJECTED',
			status_reason: 'Foto KTP buram'
		});
		render(Page);
		expect((await screen.findByTestId('store-reason')).textContent).toContain('Foto KTP buram');
	});

	it('buka toko memanggil API lalu memuat ulang', async () => {
		vi.mocked(api.getMyStore).mockResolvedValue(base);
		vi.mocked(api.setOpen).mockResolvedValue({});
		render(Page);
		await fireEvent.click(await screen.findByTestId('store-toggle-open'));
		await waitFor(() => expect(api.setOpen).toHaveBeenCalledWith(true));
		await waitFor(() => expect(api.getMyStore).toHaveBeenCalledTimes(2));
	});

	it('cooldown lokasi menampilkan pesan server', async () => {
		vi.mocked(api.getMyStore).mockResolvedValue(base);
		vi.mocked(api.requestLocationChange).mockRejectedValue(
			new ApiError(
				409,
				'LOCATION_CHANGE_COOLDOWN',
				'Lokasi toko hanya dapat diubah sekali dalam 30 hari.'
			)
		);
		render(Page);
		await screen.findByTestId('store-location-submit');
		await fireEvent.input(document.getElementById('store-lat')!, { target: { value: '-6.19' } });
		await fireEvent.input(document.getElementById('store-lng')!, { target: { value: '106.84' } });
		await fireEvent.click(screen.getByTestId('store-location-submit'));
		expect(await screen.findByText(/sekali dalam 30 hari/)).toBeTruthy();
	});

	it('lokasi menunggu persetujuan menyembunyikan formulir', async () => {
		vi.mocked(api.getMyStore).mockResolvedValue({ ...base, location_pending: true });
		render(Page);
		expect(await screen.findByTestId('store-location-pending')).toBeTruthy();
		expect(screen.queryByTestId('store-location-submit')).toBeNull();
	});

	it('peringatan tutup otomatis tampil', async () => {
		vi.mocked(api.getMyStore).mockResolvedValue({ ...base, auto_closed: true });
		render(Page);
		expect(await screen.findByTestId('store-auto-closed')).toBeTruthy();
	});
});
