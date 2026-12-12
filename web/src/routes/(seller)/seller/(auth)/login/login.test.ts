import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';

const search = vi.hoisted(() => ({ value: '' }));
vi.mock('$app/navigation', () => ({ goto: vi.fn() }));
vi.mock('$app/state', () => ({
	page: {
		get url() {
			return new URL(`http://localhost/seller/login${search.value}`);
		}
	}
}));
vi.mock('#lib/api/seller.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/seller.ts')>()),
	login: vi.fn()
}));

import { goto } from '$app/navigation';
import { ApiError } from '#lib/api/client.ts';
import * as api from '#lib/api/seller.ts';
import Page from './+page.svelte';

beforeEach(() => {
	vi.resetAllMocks();
	search.value = '';
});

const type = (id: string, v: string) =>
	fireEvent.input(document.getElementById(id)!, { target: { value: v } });

async function fill() {
	await type('login-phone', '081234567890');
	await type('login-password', 'rahasia-123');
}

describe('login penjual', () => {
	it('login sukses menuju dashboard', async () => {
		vi.mocked(api.login).mockResolvedValue({ kind: 'ok' } as never);
		render(Page);
		await fill();
		await fireEvent.click(screen.getByTestId('login-submit'));
		await waitFor(() => expect(goto).toHaveBeenCalledWith('/seller/dashboard'));
		expect(api.login).toHaveBeenCalledWith('081234567890', 'rahasia-123', undefined);
	});

	it('mengikuti next internal', async () => {
		search.value = '?next=%2Fseller%2Forders%2Fabc';
		vi.mocked(api.login).mockResolvedValue({ kind: 'ok' } as never);
		render(Page);
		await fill();
		await fireEvent.click(screen.getByTestId('login-submit'));
		await waitFor(() => expect(goto).toHaveBeenCalledWith('/seller/orders/abc'));
	});

	it('menolak next eksternal (open redirect) dan jatuh ke dashboard', async () => {
		search.value = '?next=https%3A%2F%2Fevil.example%2Fseller%2Fx';
		vi.mocked(api.login).mockResolvedValue({ kind: 'ok' } as never);
		render(Page);
		await fill();
		await fireEvent.click(screen.getByTestId('login-submit'));
		await waitFor(() => expect(goto).toHaveBeenCalledWith('/seller/dashboard'));
	});

	it('perangkat baru meminta OTP lalu mengirimnya', async () => {
		vi.mocked(api.login)
			.mockResolvedValueOnce({ kind: 'otp', resendAfterSec: 60 })
			.mockResolvedValueOnce({ kind: 'ok' } as never);
		render(Page);
		await fill();
		await fireEvent.click(screen.getByTestId('login-submit'));
		expect(await screen.findByText(/Perangkat baru/)).toBeTruthy();
		expect(goto).not.toHaveBeenCalled();
		await fireEvent.input(screen.getByTestId('login-otp'), { target: { value: '123456' } });
		await fireEvent.click(screen.getByTestId('login-submit'));
		await waitFor(() => expect(goto).toHaveBeenCalled());
		expect(api.login).toHaveBeenLastCalledWith('081234567890', 'rahasia-123', '123456');
	});

	it('kredensial salah menampilkan galat dan tidak berpindah halaman', async () => {
		vi.mocked(api.login).mockRejectedValue(
			new ApiError(401, 'INVALID_CREDENTIALS', 'Nomor atau password salah.')
		);
		render(Page);
		await fill();
		await fireEvent.click(screen.getByTestId('login-submit'));
		expect(await screen.findByTestId('login-error')).toBeTruthy();
		expect(goto).not.toHaveBeenCalled();
	});
});
