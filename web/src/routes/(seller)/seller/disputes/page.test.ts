import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));
vi.mock('#lib/api/seller.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/seller.ts')>()),
	listDisputes: vi.fn()
}));
import * as api from '#lib/api/seller.ts';
import Page from './+page.svelte';

const row = {
	id: 'd1',
	order_code: 'DDK-1',
	reason: 'DAMAGED',
	description: 'Telur pecah',
	requested_amount: 12000,
	total_amount: 39000,
	status: 'OPEN',
	seller_deadline_at: new Date(Date.now() + 3 * 3600_000).toISOString(),
	seller_awaiting: true,
	store: { id: 's', name: 'Warung' },
	refund: null
} as unknown as import('#lib/api/seller.ts').DisputeRow;

beforeEach(() => vi.resetAllMocks());

describe('daftar komplain penjual', () => {
	it('menampilkan komplain dengan sisa waktu tanggapan', async () => {
		vi.mocked(api.listDisputes).mockResolvedValue({ rows: [row], nextCursor: null });
		render(Page);
		expect(await screen.findByText('DDK-1')).toBeTruthy();
		expect(screen.getByTestId('dispute-deadline').textContent).toContain('untuk menanggapi');
		expect(screen.getByText('Barang rusak · Rp12.000')).toBeTruthy();
	});
	it('menampilkan keadaan kosong', async () => {
		vi.mocked(api.listDisputes).mockResolvedValue({ rows: [], nextCursor: null });
		render(Page);
		expect(await screen.findByTestId('disputes-empty')).toBeTruthy();
	});
	it('menampilkan pesan error server', async () => {
		vi.mocked(api.listDisputes).mockRejectedValue(new Error('gagal'));
		render(Page);
		expect(await screen.findByRole('alert')).toBeTruthy();
	});
});
