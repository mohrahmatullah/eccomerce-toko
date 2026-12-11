import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';

vi.mock('#lib/api/console.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/console.ts')>()),
	listAdmins: vi.fn(),
	createAdmin: vi.fn(),
	deactivateAdmin: vi.fn()
}));
import * as api from '#lib/api/console.ts';
import { ApiError } from '#lib/api/client.ts';
import Page from './+page.svelte';

const acc = (over: object = {}) => ({
	id: 'a1',
	email: 'ops@uji.test',
	full_name: 'Ops',
	admin_role: 'OPS_ADMIN',
	status: 'ACTIVE',
	totp_enabled: false,
	last_login_at: null,
	...over
});

beforeEach(() => vi.resetAllMocks());

describe('akun admin', () => {
	it('email duplikat: pesan "Data sudah ada." di dialog', async () => {
		vi.mocked(api.listAdmins).mockResolvedValue([acc()]);
		vi.mocked(api.createAdmin).mockRejectedValue(
			new ApiError(409, 'ALREADY_EXISTS', 'Data sudah ada.')
		);
		render(Page);
		await fireEvent.click(await screen.findByTestId('admin-create'));
		await fireEvent.input(screen.getByLabelText('Email'), { target: { value: 'ops@uji.test' } });
		await fireEvent.input(screen.getByLabelText('Nama lengkap'), { target: { value: 'Ops' } });
		await fireEvent.input(screen.getByLabelText('Sandi awal (min. 8 karakter)'), {
			target: { value: 'Sandi-Panjang-1' }
		});
		await fireEvent.click(screen.getByTestId('admin-create-submit'));
		expect((await screen.findByTestId('admin-create-error')).textContent).toBe('Data sudah ada.');
	});
	it('menonaktifkan: baris berstatus nonaktif; SUPER terakhir ditolak dengan pesan server', async () => {
		vi.mocked(api.listAdmins)
			.mockResolvedValueOnce([acc()])
			.mockResolvedValueOnce([acc({ status: 'SUSPENDED' })]);
		vi.mocked(api.deactivateAdmin).mockResolvedValue({});
		render(Page);
		await fireEvent.click(await screen.findByTestId('admin-deactivate'));
		await fireEvent.click(screen.getByTestId('admin-deactivate-confirm'));
		expect((await screen.findByTestId('admin-status')).textContent).toContain('Nonaktif');
	});
	it('LAST_SUPER_ADMIN ditampilkan', async () => {
		vi.mocked(api.listAdmins).mockResolvedValue([acc({ admin_role: 'SUPER_ADMIN' })]);
		vi.mocked(api.deactivateAdmin).mockRejectedValue(
			new ApiError(409, 'LAST_SUPER_ADMIN', 'Super admin terakhir tidak dapat dinonaktifkan.')
		);
		render(Page);
		await fireEvent.click(await screen.findByTestId('admin-deactivate'));
		await fireEvent.click(screen.getByTestId('admin-deactivate-confirm'));
		expect((await screen.findByRole('alert')).textContent).toContain(
			'Super admin terakhir tidak dapat dinonaktifkan.'
		);
	});
});
