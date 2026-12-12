/** Registri navigasi admin per sub-peran (FRD §2.2). Hanya menyembunyikan; API tetap menegakkan izin. */
export type AdminRole = 'SUPER_ADMIN' | 'OPS_ADMIN' | 'DISPUTE_MEDIATOR' | 'SUPPORT_VIEWER';

export interface NavItem {
	id: string;
	label: string;
	href: string;
	group: 'utama' | 'pengaturan';
	/** Sub-peran yang boleh membuka; `all` = semua. */
	roles: readonly AdminRole[] | 'all';
}

const ROLES: readonly string[] = ['SUPER_ADMIN', 'OPS_ADMIN', 'DISPUTE_MEDIATOR', 'SUPPORT_VIEWER'];
const SUPER_OPS = ['SUPER_ADMIN', 'OPS_ADMIN'] as const;
const SUPER = ['SUPER_ADMIN'] as const;

// Toko, Sengketa, Pesanan, Log WA: semua sub-peran boleh membaca (API change pemiliknya mengizinkan
// baca; tombol keputusan dibatasi di halamannya). Lihat openspec/frd-review.md A78.
export const NAV: readonly NavItem[] = [
	{ id: 'dashboard', label: 'Ringkasan', href: '/admin/dashboard', group: 'utama', roles: 'all' },
	{ id: 'orders', label: 'Pesanan', href: '/admin/orders', group: 'utama', roles: 'all' },
	{ id: 'stores', label: 'Toko', href: '/admin/stores', group: 'utama', roles: 'all' },
	{ id: 'buyers', label: 'Pembeli', href: '/admin/buyers', group: 'utama', roles: 'all' },
	{ id: 'disputes', label: 'Sengketa', href: '/admin/disputes', group: 'utama', roles: 'all' },
	{
		id: 'fraud-flags',
		label: 'Flag fraud',
		href: '/admin/fraud-flags',
		group: 'utama',
		roles: 'all'
	},
	{ id: 'reviews', label: 'Ulasan', href: '/admin/reviews', group: 'utama', roles: SUPER_OPS },
	{
		id: 'notifications',
		label: 'Log WA',
		href: '/admin/notifications',
		group: 'utama',
		roles: 'all'
	},
	{
		id: 'wa-templates',
		label: 'Template WA',
		href: '/admin/wa-templates',
		group: 'pengaturan',
		roles: SUPER_OPS
	},
	{
		id: 'categories',
		label: 'Kategori',
		href: '/admin/categories',
		group: 'pengaturan',
		roles: SUPER_OPS
	},
	{
		id: 'announcements',
		label: 'Pengumuman',
		href: '/admin/announcements',
		group: 'pengaturan',
		roles: SUPER_OPS
	},
	{
		id: 'reports',
		label: 'Laporan',
		href: '/admin/reports',
		group: 'pengaturan',
		roles: SUPER_OPS
	},
	{
		id: 'settings',
		label: 'Pengaturan',
		href: '/admin/settings',
		group: 'pengaturan',
		roles: SUPER
	},
	{ id: 'admins', label: 'Akun admin', href: '/admin/admins', group: 'pengaturan', roles: SUPER },
	{ id: 'audit', label: 'Audit log', href: '/admin/audit', group: 'pengaturan', roles: SUPER }
];

const allowed = (item: NavItem, role: string | null | undefined): boolean =>
	!!role &&
	ROLES.includes(role) &&
	(item.roles === 'all' || (item.roles as readonly string[]).includes(role));

export const navFor = (role: string | null | undefined): NavItem[] =>
	NAV.filter((i) => allowed(i, role));

const matches = (item: NavItem, path: string) =>
	path === item.href || path.startsWith(`${item.href}/`);

/** Rute di luar registri (mis. 404) tidak dibatasi di sini; rute terdaftar mengikuti sub-peran. */
export function canOpen(role: string | null | undefined, path: string): boolean {
	const item = NAV.find((i) => matches(i, path));
	return item ? allowed(item, role) : !!role && ROLES.includes(role);
}

export const activeItem = (path: string): NavItem | undefined => NAV.find((i) => matches(i, path));

/** Tombol ubah status pembeli (suspend/aktifkan/blacklist/blokir perangkat): SUPER, OPS, MEDIATOR. */
export const canManageUsers = (role: string | null | undefined): boolean =>
	role === 'SUPER_ADMIN' || role === 'OPS_ADMIN' || role === 'DISPUTE_MEDIATOR';
export const isSuper = (role: string | null | undefined): boolean => role === 'SUPER_ADMIN';
