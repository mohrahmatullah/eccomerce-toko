/** Registri navigasi penjual (SellerShell). Hanya tampilan; API tetap menegakkan otorisasi. */
import type { IconName } from '#lib/components/ui/Icon.svelte';

export type SellerNavId =
	| 'dashboard'
	| 'orders'
	| 'products'
	| 'store'
	| 'disputes'
	| 'strikes'
	| 'notifications'
	| 'account';

export interface SellerNavItem {
	id: SellerNavId;
	label: string;
	href: string;
	icon: IconName;
}

/** Sidebar (mulai 768 px): semua tujuan. */
export const SELLER_NAV: readonly SellerNavItem[] = [
	{ id: 'dashboard', label: 'Beranda', href: '/seller/dashboard', icon: 'home' },
	{ id: 'orders', label: 'Pesanan', href: '/seller/orders', icon: 'list' },
	{ id: 'products', label: 'Produk', href: '/seller/products', icon: 'box' },
	{ id: 'store', label: 'Toko', href: '/seller/store', icon: 'store' },
	{ id: 'disputes', label: 'Sengketa', href: '/seller/disputes', icon: 'flag' },
	{ id: 'strikes', label: 'Strike', href: '/seller/strikes', icon: 'alert' },
	{ id: 'notifications', label: 'Notifikasi', href: '/seller/notifications', icon: 'bell' },
	{ id: 'account', label: 'Akun', href: '/seller/account', icon: 'user' }
];

/** Bilah bawah (di bawah 768 px): lima tab; Sengketa, Strike, Notifikasi dijangkau dari Akun. */
export const SELLER_TABS: readonly SellerNavItem[] = SELLER_NAV.filter((i) =>
	['dashboard', 'orders', 'products', 'store', 'account'].includes(i.id)
);

const TAB_OF: Partial<Record<SellerNavId, SellerNavId>> = {
	disputes: 'account',
	strikes: 'account',
	notifications: 'account'
};

const matches = (item: SellerNavItem, path: string) =>
	path === item.href || path.startsWith(`${item.href}/`);

export const activeSellerItem = (path: string): SellerNavItem | undefined =>
	SELLER_NAV.find((i) => matches(i, path));

export function activeSellerTab(path: string): SellerNavId | undefined {
	const id = activeSellerItem(path)?.id;
	return id ? (TAB_OF[id] ?? id) : undefined;
}
