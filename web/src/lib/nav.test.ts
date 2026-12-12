import { describe, expect, it } from 'vitest';
import { NAV, activeItem, canOpen, navFor } from './nav';

const ids = (role: string) => navFor(role).map((i) => i.id);

describe('registri navigasi admin', () => {
	it('SUPER_ADMIN melihat seluruh menu dan membuka tiap halaman', () => {
		expect(navFor('SUPER_ADMIN')).toHaveLength(NAV.length);
		for (const i of NAV) expect(canOpen('SUPER_ADMIN', i.href)).toBe(true);
	});
	it('OPS_ADMIN tidak melihat pengaturan, admin, dan audit', () => {
		const got = ids('OPS_ADMIN');
		for (const hidden of ['settings', 'admins', 'audit']) expect(got).not.toContain(hidden);
		for (const shown of ['buyers', 'reports', 'announcements', 'reviews', 'categories'])
			expect(got).toContain(shown);
	});
	it('DISPUTE_MEDIATOR dan SUPPORT_VIEWER tidak melihat laporan, pengumuman, ulasan, kategori, template', () => {
		for (const role of ['DISPUTE_MEDIATOR', 'SUPPORT_VIEWER']) {
			const got = ids(role);
			for (const hidden of [
				'settings',
				'admins',
				'audit',
				'reports',
				'announcements',
				'reviews',
				'categories',
				'wa-templates'
			])
				expect(got, role).not.toContain(hidden);
			for (const shown of [
				'dashboard',
				'buyers',
				'orders',
				'stores',
				'disputes',
				'notifications',
				'fraud-flags'
			])
				expect(got, role).toContain(shown);
		}
	});
	it('URL langsung ke halaman terlarang ditolak, termasuk subpath', () => {
		expect(canOpen('SUPPORT_VIEWER', '/admin/settings')).toBe(false);
		expect(canOpen('OPS_ADMIN', '/admin/audit')).toBe(false);
		expect(canOpen('DISPUTE_MEDIATOR', '/admin/reports')).toBe(false);
		expect(canOpen('SUPPORT_VIEWER', '/admin/buyers/abc')).toBe(true);
		expect(canOpen('OPS_ADMIN', '/admin/settingsx')).toBe(true);
	});
	it('tanpa peran tidak ada akses; peran tak dikenal tidak melihat menu terbatas', () => {
		expect(navFor(null)).toHaveLength(0);
		expect(canOpen(null, '/admin/dashboard')).toBe(false);
		expect(ids('ROOT')).toHaveLength(0);
	});
	it('menu aktif dikenali dari path', () => {
		expect(activeItem('/admin/buyers/xyz')?.id).toBe('buyers');
		expect(activeItem('/admin/unknown')).toBeUndefined();
	});
	it('id dan href unik', () => {
		expect(new Set(NAV.map((i) => i.id)).size).toBe(NAV.length);
		expect(new Set(NAV.map((i) => i.href)).size).toBe(NAV.length);
	});
});
