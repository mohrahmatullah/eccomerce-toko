import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/svelte';

vi.mock('$app/state', () => ({ page: { params: { id: '0b7e0c52-1111-4222-8333-444455556666' } } }));
vi.mock('$app/navigation', () => ({ goto: vi.fn() }));
vi.mock('#lib/api/seller.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/seller.ts')>()),
	getOrder: vi.fn(),
	orderMessages: vi.fn(),
	resolveOrder: vi.fn()
}));
import * as api from '#lib/api/seller.ts';
import Page from './+page.svelte';

const base = {
	id: '0b7e0c52-1111-4222-8333-444455556666',
	order_code: 'DDK-1',
	short_code: 'ab',
	status: 'PENDING_SELLER',
	version: 1,
	total_amount: 20000,
	items_count: 1,
	distance_m: 500,
	expires_at: null,
	created_at: '2026-12-06T00:00:00Z',
	is_final: false,
	recipient_name: 'Sri',
	recipient_phone_masked: '0812****90',
	address_summary: 'Sekitar 0.5 km dari toko',
	buyer_note: null,
	seller_distance_m: null,
	waited_minutes: null,
	delivery_failed_min_wait_min: 10,
	handover_max_distance_m: 100,
	handover: null,
	items: [],
	timeline: []
};

beforeEach(() => {
	vi.resetAllMocks();
	vi.mocked(api.orderMessages).mockResolvedValue([]);
});

describe('detail pesanan penjual', () => {
	it('sebelum ACCEPTED: nomor dan alamat penuh tersembunyi', async () => {
		vi.mocked(api.getOrder).mockResolvedValue(base);
		render(Page);
		expect(await screen.findByTestId('address-summary')).toBeTruthy();
		expect(screen.queryByTestId('buyer-phone')).toBeNull();
		expect(screen.getByTestId('accept')).toBeTruthy();
		expect(screen.queryByTestId('order-chat')).toBeNull();
	});
	it('OUT_FOR_DELIVERY: input PIN dan sisa percobaan, tanpa PIN dari server', async () => {
		vi.mocked(api.getOrder).mockResolvedValue({
			...base,
			status: 'OUT_FOR_DELIVERY',
			recipient_phone: '0812',
			address_text: 'Jl. A',
			handover: {
				expires_at: '2026-12-07T00:00:00Z',
				attempts_left: 4,
				locked_until: null,
				verified_at: null,
				reissue_count: 0
			}
		});
		render(Page);
		expect(await screen.findByTestId('pin-input')).toBeTruthy();
		expect(screen.getByTestId('attempts-left').textContent).toContain('4');
		expect(screen.getByTestId('order-chat')).toBeTruthy();
	});
});
