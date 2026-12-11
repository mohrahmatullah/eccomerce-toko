import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';

vi.mock('#lib/api/console.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/console.ts')>()),
	listAnnouncements: vi.fn(),
	createAnnouncement: vi.fn()
}));
import * as api from '#lib/api/console.ts';
import { ApiError } from '#lib/api/client.ts';
import Page from './+page.svelte';

beforeEach(() => vi.resetAllMocks());

describe('pengumuman', () => {
	it('membuat pengumuman lalu memuat ulang daftar', async () => {
		vi.mocked(api.listAnnouncements)
			.mockResolvedValueOnce([])
			.mockResolvedValueOnce([
				{
					id: 'x',
					title: 'Promo Natal',
					body: 'Isi',
					severity: 'INFO',
					audience: 'ALL',
					starts_at: '2026-12-01T00:00:00Z',
					ends_at: '2026-12-30T00:00:00Z',
					is_active: true
				}
			]);
		vi.mocked(api.createAnnouncement).mockResolvedValue({});
		render(Page);
		await fireEvent.click(await screen.findByTestId('ann-create'));
		await fireEvent.input(screen.getByLabelText('Judul (3-80 karakter)'), {
			target: { value: 'Promo Natal' }
		});
		await fireEvent.click(screen.getByTestId('ann-submit'));
		expect((await screen.findByTestId('ann-title')).textContent).toBe('Promo Natal');
		expect(vi.mocked(api.createAnnouncement).mock.calls[0][0]).toMatchObject({
			title: 'Promo Natal',
			audience: 'ALL',
			is_active: true
		});
	});
	it('rentang waktu terbalik: pesan dari server di dialog', async () => {
		vi.mocked(api.listAnnouncements).mockResolvedValue([]);
		vi.mocked(api.createAnnouncement).mockRejectedValue(
			new ApiError(400, 'VALIDATION_ERROR', 'Input tidak valid.')
		);
		render(Page);
		await fireEvent.click(await screen.findByTestId('ann-create'));
		await fireEvent.click(screen.getByTestId('ann-submit'));
		expect((await screen.findByTestId('ann-error')).textContent).toBe('Input tidak valid.');
	});
});
