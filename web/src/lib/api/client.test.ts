import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ApiError, deviceId, request } from './client';
import { clearTokens, readTokens } from './seller';

beforeEach(() => localStorage.clear());

describe('deviceId', () => {
	it('stabil antar panggilan', () => {
		expect(deviceId()).toBe(deviceId());
	});
});

describe('readTokens', () => {
	it('null bila kosong atau rusak', () => {
		expect(readTokens()).toBeNull();
		localStorage.setItem('ddk_session', '{bukan json');
		expect(readTokens()).toBeNull();
	});
	it('membaca dan menghapus token', () => {
		localStorage.setItem('ddk_session', JSON.stringify({ access_token: 'a', refresh_token: 'r' }));
		expect(readTokens()).toEqual({ access_token: 'a', refresh_token: 'r' });
		clearTokens();
		expect(readTokens()).toBeNull();
	});
});

describe('request', () => {
	it('mengirim header klien dan melempar ApiError dari envelope galat', async () => {
		const fetchMock = vi.fn().mockResolvedValue(
			new Response(
				JSON.stringify({
					error: { code: 'ROLE_MISMATCH', message: 'Akun ini bukan akun penjual.' }
				}),
				{ status: 403 }
			)
		);
		vi.stubGlobal('fetch', fetchMock);
		const err = await request('/auth/seller/login', { app: 'web-seller', body: {} }).catch(
			(e) => e
		);
		expect(err).toBeInstanceOf(ApiError);
		expect(err).toMatchObject({
			status: 403,
			code: 'ROLE_MISMATCH',
			message: 'Akun ini bukan akun penjual.'
		});
		const headers = fetchMock.mock.calls[0][1].headers as Record<string, string>;
		expect(headers['X-App-Id']).toBe('web-seller');
		expect(headers['X-Device-Id']).toBe(deviceId());
	});
	it('204 tanpa body menghasilkan data kosong', async () => {
		vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response(null, { status: 204 })));
		await expect(request('/x', { app: 'web-admin', method: 'POST' })).resolves.toMatchObject({
			status: 204
		});
	});
});
