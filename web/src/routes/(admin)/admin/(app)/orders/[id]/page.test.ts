import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/svelte';

vi.mock('$app/state', () => ({ page: { params: { id: 'o1' } } }));
vi.mock('#lib/api/admin.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/admin.ts')>()),
	getAdminOrder: vi.fn(),
	forceCancelOrder: vi.fn()
}));
import * as api from '#lib/api/admin.ts';
import Page from './+page.svelte';

const order = {
	id: 'o1',
	order_code: 'DDK-1',
	short_code: 'a',
	status: 'ACCEPTED',
	total_amount: 1000,
	store: { id: 's', name: 'Warung' },
	created_at: '',
	updated_at: '',
	stuck: false,
	items: [],
	timeline: []
};

beforeEach(() => {
	localStorage.clear();
	vi.resetAllMocks();
	vi.mocked(api.getAdminOrder).mockResolvedValue(order);
});

describe('detail pesanan admin', () => {
	it('OPS_ADMIN melihat tombol batalkan paksa', async () => {
		localStorage.setItem('ddk_admin_role', 'OPS_ADMIN');
		render(Page);
		expect(await screen.findByTestId('force-cancel')).toBeTruthy();
	});
	it('SUPPORT_VIEWER tidak melihat tombol', async () => {
		localStorage.setItem('ddk_admin_role', 'SUPPORT_VIEWER');
		render(Page);
		await screen.findByTestId('admin-order-detail');
		expect(screen.queryByTestId('force-cancel')).toBeNull();
	});
});
