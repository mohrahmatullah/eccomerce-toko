import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';

vi.mock('#lib/api/console.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/console.ts')>()),
	listSettings: vi.fn(),
	saveSetting: vi.fn(),
	settingHistory: vi.fn(),
	rollbackSetting: vi.fn(),
	reauth: vi.fn()
}));
import * as api from '#lib/api/console.ts';
import { ApiError } from '#lib/api/client.ts';
import Page from './+page.svelte';

const item = {
	key: 'radius_global_max_m',
	value: 10000,
	description: 'Radius maksimum',
	updated_at: '2026-12-01T00:00:00Z',
	rule: { type: 'int' as const, min: 2000, max: 25000 }
};

beforeEach(() => {
	vi.resetAllMocks();
	vi.mocked(api.listSettings).mockResolvedValue([item]);
});

async function startEdit(value: string) {
	render(Page);
	await fireEvent.click(await screen.findByTestId('setting-edit'));
	await fireEvent.input(screen.getByLabelText('Nilai radius_global_max_m'), { target: { value } });
	await fireEvent.click(screen.getByTestId('setting-save'));
}

describe('pengaturan global', () => {
	it('tanpa jendela re-auth: modal password, lalu aksi diulang dan nilai baru tampil', async () => {
		vi.mocked(api.saveSetting)
			.mockRejectedValueOnce(new ApiError(401, 'UNAUTHENTICATED', 'Autentikasi ulang diperlukan.'))
			.mockResolvedValueOnce({ key: item.key, value: 8000, updated_at: '2026-12-02T00:00:00Z' });
		vi.mocked(api.reauth).mockResolvedValue({});
		await startEdit('8000');
		await fireEvent.input(await screen.findByLabelText('Password'), {
			target: { value: 'rahasia' }
		});
		await fireEvent.click(screen.getByTestId('reauth-submit'));
		expect((await screen.findByTestId('setting-value')).textContent).toBe('8000');
		expect(api.saveSetting).toHaveBeenCalledTimes(2);
		expect(api.saveSetting).toHaveBeenLastCalledWith(item.key, 8000, item.updated_at);
	});
	it('password re-auth salah: galat di modal, nilai tidak berubah', async () => {
		vi.mocked(api.saveSetting).mockRejectedValue(
			new ApiError(401, 'UNAUTHENTICATED', 'Autentikasi ulang diperlukan.')
		);
		vi.mocked(api.reauth).mockRejectedValue(
			new ApiError(401, 'UNAUTHENTICATED', 'Kredensial tidak valid.')
		);
		await startEdit('8000');
		await fireEvent.input(await screen.findByLabelText('Password'), { target: { value: 'salah' } });
		await fireEvent.click(screen.getByTestId('reauth-submit'));
		expect((await screen.findByTestId('reauth-error')).textContent).toBe('Kredensial tidak valid.');
		expect(api.saveSetting).toHaveBeenCalledTimes(1);
	});
	it('nilai di luar rentang: pesan validasi di kolom, nilai tetap', async () => {
		vi.mocked(api.saveSetting).mockRejectedValue(
			new ApiError(400, 'VALIDATION_ERROR', 'Input tidak valid.')
		);
		await startEdit('99999');
		expect(await screen.findByText('Input tidak valid.')).toBeTruthy();
		expect(screen.queryByTestId('reauth-modal')).toBeNull();
	});
	it('teks bukan bilangan bulat ditolak sebelum dikirim', async () => {
		await startEdit('abc');
		expect(await screen.findByText('Masukkan bilangan bulat.')).toBeTruthy();
		expect(api.saveSetting).not.toHaveBeenCalled();
	});
	it('riwayat dan rollback', async () => {
		vi.mocked(api.settingHistory)
			.mockResolvedValueOnce([
				{
					id: 1,
					old_value: 10000,
					new_value: 8000,
					changed_by: 'a',
					changed_at: '2026-12-01T00:00:00Z'
				}
			])
			.mockResolvedValueOnce([]);
		vi.mocked(api.rollbackSetting).mockResolvedValue({
			key: item.key,
			value: 10000,
			updated_at: '2026-12-03T00:00:00Z'
		});
		render(Page);
		await fireEvent.click(await screen.findByTestId('setting-history'));
		expect(await screen.findAllByTestId('history-row')).toHaveLength(1);
		await fireEvent.click(screen.getByTestId('setting-rollback'));
		expect((await screen.findByTestId('setting-value')).textContent).toBe('10000');
		expect(api.rollbackSetting).toHaveBeenCalledWith(item.key);
	});
	it('403: penolakan akses', async () => {
		vi.mocked(api.listSettings).mockRejectedValue(new ApiError(403, 'FORBIDDEN_ROLE', 'x'));
		render(Page);
		expect((await screen.findByRole('alert')).textContent).toContain(
			'Anda tidak memiliki izin untuk tindakan ini.'
		);
	});
});
