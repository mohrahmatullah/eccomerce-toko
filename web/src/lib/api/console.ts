// admin-console: dasbor, pembeli, pengaturan, akun admin, audit, pengumuman, laporan.
// Tipe ditulis tangan (skema TS belum diregenerasi; lihat frd-review A72).
import { ApiError, deviceId, readCookie, request } from './client';

const app = 'web-admin' as const;
const get = async <T>(path: string) => (await request<T>(path, { app })).data;
const send = async <T>(path: string, method: string, body: unknown = {}) =>
	(await request<T>(path, { app, method, body, csrf: true })).data;

/** Rp 12.500 (id-ID). */
export const rupiah = (n: number): string => `Rp ${new Intl.NumberFormat('id-ID').format(n)}`;
export const dateTime = (iso: string | null): string =>
	iso
		? new Intl.DateTimeFormat('id-ID', {
				dateStyle: 'medium',
				timeStyle: 'short',
				timeZone: 'Asia/Jakarta'
			}).format(new Date(iso))
		: '-';

// ---- Re-auth (jendela aksi sensitif; password) ----
export const reauth = (password: string): Promise<unknown> =>
	send('/auth/admin/reauth', 'POST', { password });

// ---- Dasbor ----
export interface Summary {
	orders_today: number;
	orders_active: number;
	gmv_today: number;
	cancel_rate_pct: number;
	avg_seller_response_sec: number | null;
	disputes_open: number;
	disputes_sla_breached: number;
	stores_pending: number;
	wa_failed_24h: number;
	gps_mock_incidents_24h: number;
}
export const getSummary = () => get<Summary>('/admin/dashboard/summary');

// ---- Pembeli ----
export interface BuyerRow {
	id: string;
	full_name: string;
	phone_e164: string | null;
	status: 'ACTIVE' | 'SUSPENDED' | 'BLACKLISTED' | 'PENDING_VERIFICATION' | 'DELETED';
	trust: string | null;
	completed_orders: number;
	active_strikes: number;
	created_at: string;
}
export interface BuyerDetail extends Omit<BuyerRow, 'active_strikes'> {
	status_reason: string | null;
	status_until: string | null;
	cod_blocked_until: string | null;
	blacklisted: boolean;
	devices: Array<{
		id: string;
		platform: string;
		app_pkg: string;
		is_blocked: boolean;
		first_seen_at: string;
		last_seen_at: string;
	}>;
	orders: Array<{
		id: string;
		order_code: string;
		status: string;
		total_amount: number;
		created_at: string;
	}>;
	strikes: Array<{
		id: string;
		code: string;
		points: number;
		created_at: string;
		expires_at: string;
		active: boolean;
	}>;
	disputes: Array<{
		id: string;
		order_id: string;
		status: string;
		reason: string;
		created_at: string;
	}>;
}
export async function listBuyers(q: string, cursor?: string) {
	const p = new URLSearchParams();
	if (q) p.set('q', q);
	if (cursor) p.set('cursor', cursor);
	const r = await request<BuyerRow[]>(`/admin/buyers?${p}`, { app });
	return { rows: r.data, next: (r.meta?.next_cursor as string | null | undefined) ?? null };
}
export const getBuyer = (id: string) => get<BuyerDetail>(`/admin/buyers/${id}`);
export const suspendBuyer = (id: string, reason: string, until?: string) =>
	send(`/admin/users/${id}/suspend`, 'POST', { reason, until });
export const activateBuyer = (id: string, reason?: string) =>
	send(`/admin/users/${id}/activate`, 'POST', { reason });
export const blacklistBuyer = (id: string, reason: string, expires_at?: string) =>
	send(`/admin/users/${id}/blacklist`, 'POST', { kind: 'PHONE', reason, expires_at });
export const revokeBlacklist = (id: string, reason: string) =>
	send(`/admin/users/${id}/blacklist/revoke`, 'POST', { kind: 'PHONE', reason });
export const blockDevice = (id: string, deviceId: string, reason: string) =>
	send(`/admin/users/${id}/devices/${deviceId}/block`, 'POST', { reason });
export const resetStrikes = (id: string, reason: string) =>
	send(`/admin/users/${id}/strikes/reset`, 'POST', { reason });

// ---- Pengaturan ----
export type SettingRule =
	| { type: 'int'; min: number; max: number | null }
	| { type: 'text'; min: number; max: number }
	| { type: 'enum'; values: string[] }
	| { type: 'bool' | 'semver' | 'int_list' | 'str_list' };
export interface SettingItem {
	key: string;
	value: unknown;
	description: string | null;
	updated_at: string;
	rule: SettingRule | null;
}
export interface SettingHistory {
	id: number;
	old_value: unknown;
	new_value: unknown;
	changed_by: string;
	changed_at: string;
}
export const listSettings = async () =>
	(await get<{ items: SettingItem[] }>('/admin/settings')).items;
export const settingHistory = async (key: string) =>
	(await get<{ items: SettingHistory[] }>(`/admin/settings/${key}/history`)).items;
export const saveSetting = (key: string, value: unknown, expected_updated_at: string) =>
	send<{ key: string; value: unknown; updated_at: string }>(`/admin/settings/${key}`, 'PUT', {
		value,
		expected_updated_at
	});
export const rollbackSetting = (key: string) =>
	send<{ key: string; value: unknown; updated_at: string }>(
		`/admin/settings/${key}/rollback`,
		'POST'
	);

/** Teks isian -> nilai JSON sesuai aturan key; galat bila tidak cocok tipe. */
export function parseSettingInput(text: string, rule: SettingRule | null): unknown {
	const t = text.trim();
	switch (rule?.type) {
		case 'int': {
			if (!/^-?\d+$/.test(t)) throw new Error('Masukkan bilangan bulat.');
			return Number(t);
		}
		case 'bool':
			if (t !== 'true' && t !== 'false') throw new Error('Isi true atau false.');
			return t === 'true';
		case 'int_list':
		case 'str_list':
			try {
				const v = JSON.parse(t);
				if (!Array.isArray(v)) throw new Error();
				return v;
			} catch {
				throw new Error('Masukkan daftar JSON, mis. [1000, 3000].');
			}
		default:
			return t;
	}
}
export const formatSettingValue = (v: unknown): string =>
	typeof v === 'string' ? v : JSON.stringify(v);

// ---- Akun admin ----
export interface AdminAccount {
	id: string;
	email: string | null;
	full_name: string;
	admin_role: string | null;
	status: string;
	totp_enabled: boolean;
	last_login_at: string | null;
}
export const listAdmins = async () =>
	(await request<AdminAccount[]>('/admin/admins', { app })).data;
export const createAdmin = (b: {
	email: string;
	full_name: string;
	admin_role: string;
	password: string;
}) => send('/admin/admins', 'POST', b);
export const changeAdminRole = (id: string, admin_role: string) =>
	send(`/admin/admins/${id}`, 'PUT', { admin_role });
export const deactivateAdmin = (id: string) => send(`/admin/admins/${id}/deactivate`, 'POST');
export const resetAdmin2fa = (id: string) => send(`/admin/admins/${id}/reset-2fa`, 'POST');

// ---- Audit ----
export interface AuditRow {
	id: number;
	created_at: string;
	admin_email: string | null;
	action: string;
	target_type: string;
	target_id: string;
	reason: string | null;
	ip: string | null;
}
export interface AuditFilter {
	action?: string;
	cursor?: string;
}
const auditQuery = (f: AuditFilter) => {
	const p = new URLSearchParams();
	if (f.action) p.set('action', f.action);
	if (f.cursor) p.set('cursor', f.cursor);
	return p;
};
export async function listAudit(f: AuditFilter) {
	const r = await request<AuditRow[]>(`/admin/audit-logs?${auditQuery(f)}`, { app });
	return { rows: r.data, next: (r.meta?.next_cursor as string | null | undefined) ?? null };
}
export const auditCsvPath = (f: AuditFilter) => {
	const p = auditQuery({ action: f.action });
	p.set('format', 'csv');
	return `/admin/audit-logs?${p}`;
};

// ---- Pengumuman ----
export interface Announcement {
	id: string;
	title: string;
	body: string;
	severity: 'INFO' | 'WARNING';
	audience: 'BUYER' | 'SELLER' | 'ALL';
	starts_at: string;
	ends_at: string;
	is_active: boolean;
}
export type AnnouncementInput = Omit<Announcement, 'id'>;
export const listAnnouncements = async () =>
	(await request<Announcement[]>('/admin/announcements', { app })).data;
export const createAnnouncement = (b: AnnouncementInput) => send('/admin/announcements', 'POST', b);
export const patchAnnouncement = (id: string, b: Partial<AnnouncementInput>) =>
	send(`/admin/announcements/${id}`, 'PUT', b);
export const deleteAnnouncement = (id: string) => send(`/admin/announcements/${id}`, 'DELETE');

// ---- Unduh CSV (cookie sesi; hasil disimpan lewat tautan sementara) ----
export async function downloadCsv(path: string, filename: string): Promise<void> {
	const res = await fetch(`/api/v1${path}`, {
		headers: {
			'X-App-Id': app,
			'X-App-Version': '1.0.0',
			'X-Device-Id': deviceId(),
			'X-CSRF-Token': readCookie('ddk_csrf') ?? ''
		}
	});
	if (!res.ok) {
		const e =
			((await res.json().catch(() => ({}))) as { error?: { code?: string; message?: string } })
				.error ?? {};
		throw new ApiError(
			res.status,
			e.code ?? 'UNKNOWN',
			e.message ?? 'Terjadi kesalahan. Coba lagi.'
		);
	}
	const url = URL.createObjectURL(await res.blob());
	const a = document.createElement('a');
	a.href = url;
	a.download = filename;
	document.body.appendChild(a);
	a.click();
	a.remove();
	URL.revokeObjectURL(url);
}
export const reportPath = (name: 'orders' | 'stores' | 'cancellations') =>
	`/admin/reports/${name}.csv`;

/** Aksi sensitif tanpa jendela re-auth: API membalas 401 (`UNAUTHENTICATED`, "Autentikasi ulang diperlukan."). */
export const needsReauth = (e: unknown): boolean => e instanceof ApiError && e.status === 401;
