import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';

vi.mock('$app/state', () => ({
	page: { url: new URL('http://localhost/admin/reviews?store_id=s1') }
}));
vi.mock('#lib/api/admin.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/admin.ts')>()),
	listAdminReviews: vi.fn(),
	hideReview: vi.fn(),
	unhideReview: vi.fn()
}));
import { ApiError } from '#lib/api/client.ts';
import * as api from '#lib/api/admin.ts';
import Page from './+page.svelte';

const row = (over: object) =>
	({
		id: 'r1',
		store_id: 's1',
		store_name: 'Warung Sayur',
		order_id: 'o1',
		buyer_name: 'Budi',
		rating: 4,
		comment: 'Segar',
		is_hidden: false,
		hidden_reason: null,
		created_at: '2026-12-11T03:00:00Z',
		...over
	}) as import('#lib/api/admin.ts').ReviewRow;

beforeEach(() => vi.resetAllMocks());

describe('moderasi ulasan admin', () => {
	it('menampilkan daftar dengan status dan memuat ulang setelah menyembunyikan', async () => {
		vi.mocked(api.listAdminReviews)
			.mockResolvedValueOnce({ rows: [row({})], nextCursor: null })
			.mockResolvedValueOnce({ rows: [row({ is_hidden: true })], nextCursor: null });
		vi.mocked(api.hideReview).mockResolvedValue();
		render(Page);
		expect(await screen.findByText('Warung Sayur')).toBeTruthy();
		expect(api.listAdminReviews).toHaveBeenCalledWith({ storeId: 's1', hidden: undefined });
		expect(screen.getByTestId('review-status').textContent).toContain('Tampil');
		await fireEvent.click(screen.getByTestId('review-hide'));
		await fireEvent.input(screen.getByLabelText('Alasan (opsional)'), {
			target: { value: 'Kata kasar' }
		});
		await fireEvent.click(screen.getByTestId('review-hide-confirm'));
		expect(api.hideReview).toHaveBeenCalledWith('r1', 'Kata kasar');
		expect((await screen.findByTestId('review-unhide')).textContent).toContain('Tampilkan');
		expect(screen.getByTestId('review-status').textContent).toContain('Tersembunyi');
	});
	it('menampilkan kembali ulasan tersembunyi', async () => {
		vi.mocked(api.listAdminReviews).mockResolvedValue({
			rows: [row({ is_hidden: true })],
			nextCursor: null
		});
		vi.mocked(api.unhideReview).mockResolvedValue();
		render(Page);
		await fireEvent.click(await screen.findByTestId('review-unhide'));
		expect(api.unhideReview).toHaveBeenCalledWith('r1');
	});
	it('403 dari API: penolakan akses dengan pesan baku', async () => {
		vi.mocked(api.listAdminReviews).mockRejectedValue(new ApiError(403, 'FORBIDDEN_ROLE', 'x'));
		render(Page);
		expect((await screen.findByRole('alert')).textContent).toContain(
			'Anda tidak memiliki izin untuk tindakan ini.'
		);
		expect(screen.queryByTestId('review-hide')).toBeNull();
	});
	it('kosong', async () => {
		vi.mocked(api.listAdminReviews).mockResolvedValue({ rows: [], nextCursor: null });
		render(Page);
		expect(await screen.findByTestId('reviews-empty')).toBeTruthy();
	});
});
