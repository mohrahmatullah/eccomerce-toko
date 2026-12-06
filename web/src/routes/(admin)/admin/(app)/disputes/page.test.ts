import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/svelte';

vi.mock('#lib/api/admin.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/admin.ts')>()),
	listAdminDisputes: vi.fn()
}));
import { ApiError } from '#lib/api/client.ts';
import * as api from '#lib/api/admin.ts';
import Page from './+page.svelte';

const row = (over: object) =>
	({
		id: 'd1',
		order_code: 'DDK-1',
		reason: 'DAMAGED',
		requested_amount: 12000,
		status: 'SELLER_RESPONDED',
		sla_overdue: false,
		store: { id: 's', name: 'Warung' },
		refund: null,
		...over
	}) as unknown as import('#lib/api/admin.ts').DisputeRow;

beforeEach(() => vi.resetAllMocks());

describe('antrean sengketa admin', () => {
	it('menandai lewat SLA dan laporan belum diterima', async () => {
		vi.mocked(api.listAdminDisputes).mockResolvedValue({
			rows: [
				row({ sla_overdue: true }),
				row({
					id: 'd2',
					order_code: 'DDK-2',
					status: 'RESOLVED_REFUND',
					refund: { status: 'SELLER_CLAIMS_PAID', buyer_reported_not_received: true }
				})
			],
			nextCursor: null
		});
		render(Page);
		expect(await screen.findByText('DDK-1')).toBeTruthy();
		expect(screen.getByTestId('sla-overdue').textContent).toContain('Lewat SLA');
		expect(screen.getByTestId('refund-reported').textContent).toContain(
			'Dilaporkan belum diterima'
		);
		expect(api.listAdminDisputes).toHaveBeenCalledWith({ status: undefined, queue: true });
	});
	it('403 dari API: penolakan akses', async () => {
		vi.mocked(api.listAdminDisputes).mockRejectedValue(new ApiError(403, 'FORBIDDEN_ROLE', 'x'));
		render(Page);
		expect((await screen.findByRole('alert')).textContent).toContain(
			'Anda tidak berhak mengakses halaman ini.'
		);
	});
	it('kosong', async () => {
		vi.mocked(api.listAdminDisputes).mockResolvedValue({ rows: [], nextCursor: null });
		render(Page);
		expect(await screen.findByTestId('disputes-empty')).toBeTruthy();
	});
});
