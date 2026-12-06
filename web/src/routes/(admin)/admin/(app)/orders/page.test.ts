import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import { ApiError } from '#lib/api/client.ts';

vi.mock('#lib/api/admin.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/admin.ts')>()),
	listAdminOrders: vi.fn()
}));
import * as api from '#lib/api/admin.ts';
import Page from './+page.svelte';

beforeEach(() => vi.resetAllMocks());

describe('daftar pesanan admin', () => {
	it('menandai pesanan macet', async () => {
		vi.mocked(api.listAdminOrders).mockResolvedValue({
			rows: [
				{
					id: 'o1',
					order_code: 'DDK-1',
					short_code: 'a',
					status: 'PENDING_SELLER',
					total_amount: 1000,
					store: { id: 's', name: 'Warung' },
					created_at: '',
					updated_at: '',
					stuck: true
				}
			],
			nextCursor: null
		});
		render(Page);
		expect(await screen.findByTestId('stuck-flag')).toBeTruthy();
	});
	it('403: pesan penolakan', async () => {
		vi.mocked(api.listAdminOrders).mockRejectedValue(new ApiError(403, 'FORBIDDEN', 'x'));
		render(Page);
		expect(await screen.findByText('Anda tidak berhak mengakses halaman ini.')).toBeTruthy();
	});
});
