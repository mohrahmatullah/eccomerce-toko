import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';

vi.mock('#lib/api/console.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/console.ts')>()),
	listBuyers: vi.fn()
}));
import * as api from '#lib/api/console.ts';
import Page from './+page.svelte';

beforeEach(() => vi.resetAllMocks());

const buyer = {
	id: 'b1',
	full_name: 'Budi Santoso',
	phone_e164: '+6281311111111',
	status: 'SUSPENDED' as const,
	trust: 'NEW',
	completed_orders: 2,
	active_strikes: 1,
	created_at: '2026-12-01T00:00:00Z'
};

describe('daftar pembeli', () => {
	it('menampilkan baris dengan status titik + teks', async () => {
		vi.mocked(api.listBuyers).mockResolvedValue({ rows: [buyer], next: null });
		render(Page);
		expect(await screen.findByText('Budi Santoso')).toBeTruthy();
		expect(screen.getByText('Ditangguhkan')).toBeTruthy();
	});
	it('pencarian tanpa hasil menampilkan state kosong', async () => {
		vi.mocked(api.listBuyers).mockResolvedValue({ rows: [], next: null });
		render(Page);
		await fireEvent.input(screen.getByLabelText('Cari nama atau nomor'), {
			target: { value: 'zzz' }
		});
		await fireEvent.click(screen.getByTestId('buyer-search-submit'));
		expect(await screen.findByTestId('buyers-empty')).toBeTruthy();
		expect(api.listBuyers).toHaveBeenLastCalledWith('zzz', undefined);
	});
});
