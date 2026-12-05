import { describe, expect, it, vi } from 'vitest';
import { ApiError } from '#lib/api/client.ts';
import { loginUrlFor, resolveDeepLink, safeNext } from './deep-link';

describe('safeNext', () => {
	it.each([
		['/seller/orders/AB12CD', '/seller/orders/AB12CD'],
		['/seller/dashboard', '/seller/dashboard']
	])('menerima path internal %s', (raw, out) => expect(safeNext(raw)).toBe(out));

	it.each([
		null,
		'',
		'https://evil.example/seller/x',
		'//evil.example/seller/x',
		'/\\evil.example',
		'/seller/../admin/dashboard',
		'/admin/dashboard',
		'/seller',
		'seller/orders/1',
		'/seller/orders/1?token=abc',
		'/seller/orders/1#x',
		'/seller//evil.example',
		'javascript:alert(1)'
	])('menolak %s', (raw) => expect(safeNext(raw)).toBeNull());
});

describe('loginUrlFor', () => {
	it('membawa next ke detail pesanan dan tidak pernah membawa token', () => {
		const u = loginUrlFor('AB12CD');
		expect(u).toBe('/seller/login?next=%2Fseller%2Forders%2FAB12CD');
		expect(u).not.toContain('token');
	});
});

describe('resolveDeepLink', () => {
	const deps = (over: Partial<Parameters<typeof resolveDeepLink>[1]> = {}) => ({
		hasSession: () => true,
		resolveOrder: vi.fn().mockResolvedValue({ order_id: 'o1' }),
		...over
	});

	it('tanpa sesi -> login dengan next, tanpa memanggil API', async () => {
		const d = deps({ hasSession: () => false });
		expect(await resolveDeepLink('AB12CD', d)).toEqual({
			kind: 'redirect',
			to: '/seller/login?next=%2Fseller%2Forders%2FAB12CD'
		});
		expect(d.resolveOrder).not.toHaveBeenCalled();
	});

	it('dengan sesi dan pesanan milik toko -> detail pesanan', async () => {
		expect(await resolveDeepLink('AB12CD', deps())).toEqual({
			kind: 'redirect',
			to: '/seller/orders/AB12CD'
		});
	});

	it('404 (pesanan toko lain / tidak ada) -> tidak ditemukan', async () => {
		const d = deps({
			resolveOrder: vi.fn().mockRejectedValue(new ApiError(404, 'NOT_FOUND', 'x'))
		});
		expect(await resolveDeepLink('AB12CD', d)).toEqual({
			kind: 'not_found',
			message: 'Pesanan tidak ditemukan.'
		});
	});

	it('401 (sesi habis) -> login dengan next', async () => {
		const d = deps({
			resolveOrder: vi.fn().mockRejectedValue(new ApiError(401, 'UNAUTHENTICATED', 'x'))
		});
		expect((await resolveDeepLink('AB12CD', d)).kind).toBe('redirect');
	});

	it('galat lain -> pesan galat, bukan redirect', async () => {
		const d = deps({ resolveOrder: vi.fn().mockRejectedValue(new Error('net')) });
		expect((await resolveDeepLink('AB12CD', d)).kind).toBe('error');
	});

	it('kode tidak valid -> tidak ditemukan tanpa panggilan API', async () => {
		const d = deps();
		expect((await resolveDeepLink('a/../b', d)).kind).toBe('not_found');
		expect(d.resolveOrder).not.toHaveBeenCalled();
	});
});
