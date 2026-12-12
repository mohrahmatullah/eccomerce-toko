import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));
vi.mock('#lib/api/seller.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/seller.ts')>()),
	requestResetOtp: vi.fn(),
	resetPassword: vi.fn()
}));

import { goto } from '$app/navigation';
import { ApiError } from '#lib/api/client.ts';
import * as api from '#lib/api/seller.ts';
import Page from './+page.svelte';

beforeEach(() => vi.resetAllMocks());

const type = (id: string, v: string) =>
	fireEvent.input(document.getElementById(id)!, { target: { value: v } });

describe('lupa password penjual', () => {
	it('langkah 1 meminta kode dan menampilkan pesan netral', async () => {
		vi.mocked(api.requestResetOtp).mockResolvedValue();
		render(Page);
		await type('forgot-phone', '081234567890');
		await fireEvent.click(screen.getByTestId('forgot-submit'));
		expect(await screen.findByTestId('forgot-sent')).toBeTruthy();
		expect(api.requestResetOtp).toHaveBeenCalledWith('081234567890');
		expect(screen.getByTestId('forgot-new-password')).toBeTruthy();
	});

	it('langkah 2 mengganti password lalu kembali ke login', async () => {
		vi.mocked(api.requestResetOtp).mockResolvedValue();
		vi.mocked(api.resetPassword).mockResolvedValue();
		render(Page);
		await type('forgot-phone', '081234567890');
		await fireEvent.click(screen.getByTestId('forgot-submit'));
		await screen.findByTestId('forgot-sent');
		await fireEvent.input(screen.getByTestId('forgot-otp'), { target: { value: '654321' } });
		await type('forgot-new-password', 'password-baru-9');
		await fireEvent.click(screen.getByTestId('forgot-submit'));
		await waitFor(() => expect(goto).toHaveBeenCalledWith('/seller/login'));
		expect(api.resetPassword).toHaveBeenCalledWith('081234567890', '654321', 'password-baru-9');
	});

	it('galat server ditampilkan dan tidak berpindah halaman', async () => {
		vi.mocked(api.requestResetOtp).mockRejectedValue(
			new ApiError(429, 'RATE_LIMITED', 'Terlalu banyak percobaan.')
		);
		render(Page);
		await type('forgot-phone', '081234567890');
		await fireEvent.click(screen.getByTestId('forgot-submit'));
		expect(await screen.findByTestId('forgot-error')).toBeTruthy();
		expect(screen.queryByTestId('forgot-sent')).toBeNull();
		expect(goto).not.toHaveBeenCalled();
	});
});
