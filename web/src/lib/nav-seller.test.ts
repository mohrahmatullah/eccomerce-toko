import { describe, expect, it } from 'vitest';
import { SELLER_NAV, SELLER_TABS, activeSellerItem, activeSellerTab } from './nav-seller';

describe('registri navigasi penjual', () => {
	it('bilah bawah tepat lima tab dengan urutan Beranda, Pesanan, Produk, Toko, Akun', () => {
		expect(SELLER_TABS.map((t) => t.label)).toEqual([
			'Beranda',
			'Pesanan',
			'Produk',
			'Toko',
			'Akun'
		]);
	});
	it('sidebar memuat semua tujuan, termasuk Sengketa, Strike, Notifikasi', () => {
		const labels = SELLER_NAV.map((i) => i.label);
		for (const l of ['Sengketa', 'Strike', 'Notifikasi']) expect(labels).toContain(l);
		expect(SELLER_NAV.every((i) => i.href.startsWith('/seller/'))).toBe(true);
	});
	it('tab aktif mengikuti awalan jalur, sub-halaman ikut menyala', () => {
		expect(activeSellerTab('/seller/dashboard')).toBe('dashboard');
		expect(activeSellerTab('/seller/orders/abc')).toBe('orders');
		expect(activeSellerTab('/seller/products/new')).toBe('products');
		expect(activeSellerTab('/seller/store')).toBe('store');
	});
	it('Sengketa, Strike, Notifikasi dijangkau lewat Akun sehingga tab Akun menyala', () => {
		for (const p of [
			'/seller/account',
			'/seller/disputes',
			'/seller/disputes/9',
			'/seller/strikes',
			'/seller/notifications'
		])
			expect(activeSellerTab(p), p).toBe('account');
	});
	it('jalur di luar registri tidak menyalakan apa pun', () => {
		expect(activeSellerTab('/seller/login')).toBeUndefined();
		expect(activeSellerItem('/seller/login')).toBeUndefined();
	});
	it('item sidebar aktif tepat sesuai halaman (bukan Akun untuk Sengketa)', () => {
		expect(activeSellerItem('/seller/disputes/9')?.id).toBe('disputes');
		expect(activeSellerItem('/seller/orders')?.id).toBe('orders');
	});
});
