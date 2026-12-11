import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';

vi.mock('#lib/api/console.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/console.ts')>()),
	downloadCsv: vi.fn()
}));
import * as api from '#lib/api/console.ts';
import { ApiError } from '#lib/api/client.ts';
import Page from './+page.svelte';

beforeEach(() => vi.resetAllMocks());

describe('laporan', () => {
	it('tiga laporan diunduh dari path masing-masing', async () => {
		vi.mocked(api.downloadCsv).mockResolvedValue();
		render(Page);
		await fireEvent.click(screen.getByTestId('report-orders'));
		await fireEvent.click(screen.getByTestId('report-stores'));
		await fireEvent.click(screen.getByTestId('report-cancellations'));
		expect(vi.mocked(api.downloadCsv).mock.calls.map((c) => c[0])).toEqual([
			'/admin/reports/orders.csv',
			'/admin/reports/stores.csv',
			'/admin/reports/cancellations.csv'
		]);
	});
	it('403 ditampilkan', async () => {
		vi.mocked(api.downloadCsv).mockRejectedValue(
			new ApiError(403, 'FORBIDDEN_ROLE', 'Anda tidak memiliki akses.')
		);
		render(Page);
		await fireEvent.click(screen.getByTestId('report-orders'));
		expect((await screen.findByRole('alert')).textContent).toContain('Anda tidak memiliki akses.');
	});
});
