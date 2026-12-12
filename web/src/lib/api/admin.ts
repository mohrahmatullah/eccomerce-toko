import { request } from './client';
import type { components } from './schema';

const app = 'web-admin' as const;
const MFA_KEY = 'ddk_mfa';
const ROLE_KEY = 'ddk_admin_role';

type Schemas = components['schemas'];
export type MfaChallenge = Schemas['AdminLoginResult'];
export type AdminSession = Schemas['AdminSessionData'];

/** Tantangan MFA disimpan di sessionStorage (tab ini saja, hilang saat tab ditutup). */
export const readChallenge = (): MfaChallenge | null => {
	const raw = sessionStorage.getItem(MFA_KEY);
	return raw ? (JSON.parse(raw) as MfaChallenge) : null;
};
export const clearChallenge = () => sessionStorage.removeItem(MFA_KEY);

export async function login(email: string, password: string): Promise<void> {
	const r = await request<MfaChallenge>('/auth/admin/login', { app, body: { email, password } });
	sessionStorage.setItem(MFA_KEY, JSON.stringify(r.data));
}

export async function verifyMfa(
	mfa_token: string,
	code: string,
	recovery = false
): Promise<AdminSession> {
	const body = recovery ? { mfa_token, recovery_code: code } : { mfa_token, code };
	const r = await request<AdminSession>('/auth/admin/mfa/verify', { app, body });
	clearChallenge();
	// Hanya untuk menyesuaikan tampilan; penegakan peran tetap di API.
	localStorage.setItem(ROLE_KEY, r.data.user.admin_role);
	return r.data;
}

export async function logout(): Promise<void> {
	localStorage.removeItem(ROLE_KEY);
	await request('/auth/admin/logout', { app, method: 'POST', csrf: true });
}

// ---- Peran (untuk menyembunyikan aksi; API tetap menolak peran yang salah) ----
export const adminRole = (): string | null => localStorage.getItem(ROLE_KEY);
const OPS_ROLES = ['OPS_ADMIN', 'SUPER_ADMIN'];
/** Tombol kirim ulang notifikasi: hanya OPS_ADMIN/SUPER_ADMIN. */
export const canRetry = (role: string | null): boolean => !!role && OPS_ROLES.includes(role);
/** Peran yang pasti ditolak halaman template (peran tidak diketahui tetap dicoba ke API). */
export const isTemplateRoleDenied = (role: string | null): boolean =>
	!!role && !OPS_ROLES.includes(role);

// ---- Notifikasi (notifications-worker 5.1) ----
export type NotificationChannel = 'WHATSAPP' | 'FCM' | 'WEBPUSH' | 'SMS';
export type NotificationStatus =
	'QUEUED' | 'SENDING' | 'SENT' | 'DELIVERED' | 'READ' | 'FAILED' | 'CANCELLED';

export interface NotificationRow {
	id: string;
	channel: NotificationChannel;
	/** Sudah dimasker oleh server. */
	to_address: string;
	order_id: string | null;
	order_code: string | null;
	template: string;
	status: NotificationStatus;
	attempts: number;
	error_code: string | null;
	error_detail: string | null;
	created_at: string;
	sent_at: string | null;
	delivered_at: string | null;
}

export interface NotificationFilter {
	order_id?: string;
	phone?: string;
	status?: NotificationStatus;
	channel?: NotificationChannel;
	cursor?: string;
	limit?: number;
}

export interface NotificationHealth {
	queue_depth: number;
	failed_count: number;
	/** 0..1 */
	wa_failure_ratio: number;
	degraded: boolean;
}

export async function listNotifications(
	f: NotificationFilter = {}
): Promise<{ rows: NotificationRow[]; nextCursor: string | null }> {
	const q = new URLSearchParams();
	for (const [k, v] of Object.entries(f)) if (v !== undefined && v !== '') q.set(k, String(v));
	const qs = q.size ? `?${q}` : '';
	const r = await request<NotificationRow[]>(`/admin/notifications${qs}`, { app });
	return { rows: r.data, nextCursor: (r.meta?.next_cursor as string | null | undefined) ?? null };
}

export const notificationHealth = async (): Promise<NotificationHealth> =>
	(await request<NotificationHealth>('/admin/notifications/health', { app })).data;

export const retryNotification = async (id: string): Promise<{ id: string; status: 'QUEUED' }> =>
	(
		await request<{ id: string; status: 'QUEUED' }>(
			`/admin/notifications/${encodeURIComponent(id)}/retry`,
			{ app, method: 'POST', csrf: true }
		)
	).data;

// ---- Template WhatsApp (notifications-worker 5.2) ----
export interface WaVariable {
	name: string;
	example: string;
}
export type WaCategory = 'UTILITY' | 'AUTHENTICATION' | 'MARKETING';

export interface WaTemplate {
	name: string;
	language: string;
	category: WaCategory;
	body_preview: string;
	variables: WaVariable[];
	meta_status: string;
	is_active: boolean;
	updated_at: string;
}

export type WaTemplateInput = Pick<
	WaTemplate,
	'body_preview' | 'variables' | 'category' | 'language' | 'is_active'
>;

export const listWaTemplates = async (): Promise<WaTemplate[]> =>
	(await request<WaTemplate[]>('/admin/wa-templates', { app })).data;

export const saveWaTemplate = async (name: string, body: WaTemplateInput): Promise<WaTemplate> =>
	(
		await request<WaTemplate>(`/admin/wa-templates/${encodeURIComponent(name)}`, {
			app,
			method: 'PUT',
			body,
			csrf: true
		})
	).data;

export const testWaTemplate = async (name: string): Promise<{ status: 'SENT'; message: string }> =>
	(
		await request<{ status: 'SENT'; message: string }>(
			`/admin/wa-templates/${encodeURIComponent(name)}/test`,
			{ app, method: 'POST', csrf: true }
		)
	).data;

/** Pratinjau di klien: `{{i}}` diganti contoh variabel ke-i (mulai 1). Penanda di luar jumlah variabel dibiarkan. */
export const renderPreview = (body: string, variables: WaVariable[]): string =>
	body.replace(/\{\{(\d+)\}\}/g, (m, n: string) => variables[Number(n) - 1]?.example ?? m);

// ---- Toko (store-onboarding-kyc 5.3) ----
export type StoreStatus = 'PENDING_REVIEW' | 'ACTIVE' | 'REJECTED' | 'SUSPENDED';

export interface StoreRow {
	id: string;
	name: string;
	status: StoreStatus;
	created_at: string;
	location_pending: boolean;
}

export interface StoreDetail {
	id: string;
	name: string;
	status: StoreStatus;
	status_reason: string | null;
	/** Hanya 4 digit terakhir; NIK utuh tidak pernah dikirim ke peramban. */
	ktp_last4: string | null;
	delivery_radius_m: number;
	documents: Array<{ doc_type: 'KTP' | 'SELFIE_KTP' | 'STORE_FRONT'; media_id: string }>;
}

export type StoreDecision = 'approve' | 'reject' | 'suspend' | 'activate';

export const listStores = async (status?: StoreStatus): Promise<StoreRow[]> =>
	(await request<StoreRow[]>(`/admin/stores${status ? `?status=${status}` : ''}`, { app })).data;

export const getStore = async (id: string): Promise<StoreDetail> =>
	(await request<StoreDetail>(`/admin/stores/${encodeURIComponent(id)}`, { app })).data;

export const decideStore = async (id: string, action: StoreDecision, reason?: string) =>
	(
		await request<{ id: string; status: StoreStatus }>(
			`/admin/stores/${encodeURIComponent(id)}/${action}`,
			{ app, method: 'POST', csrf: true, body: reason ? { reason } : {} }
		)
	).data;

export const decideStoreLocation = async (
	id: string,
	action: 'approve' | 'reject',
	reason?: string
) =>
	(
		await request<{ id: string; location: 'APPROVED' | 'REJECTED' }>(
			`/admin/stores/${encodeURIComponent(id)}/location/${action}`,
			{ app, method: 'POST', csrf: true, body: reason ? { reason } : {} }
		)
	).data;

/** URL baca dokumen KYC berumur <= 60 detik; setiap permintaan tercatat di audit server. */
export const kycDocumentUrl = async (id: string, docType: string) =>
	(
		await request<{ url: string; expires_in: number }>(
			`/admin/stores/${encodeURIComponent(id)}/documents/${encodeURIComponent(docType)}/url`,
			{ app }
		)
	).data;

/** Peran yang boleh memutuskan toko (FRD §2.2 ManageStores); API tetap menolak peran lain. */
export const canManageStores = (role: string | null): boolean => !!role && OPS_ROLES.includes(role);

// ---- Kategori (catalog-products) ----
export interface CategoryRow {
	id: string;
	parent_id: string | null;
	name: string;
	slug: string;
	sort_order: number;
	is_active: boolean;
	is_prohibited: boolean;
	product_count: number;
}
export interface CategoryInput {
	name: string;
	parent_id?: string | null;
	sort_order?: number;
	is_active?: boolean;
	is_prohibited?: boolean;
}
export const listCategories = async (): Promise<CategoryRow[]> =>
	(await request<CategoryRow[]>('/admin/categories', { app })).data;
export const createCategory = async (b: CategoryInput) =>
	(await request<{ id: string }>('/admin/categories', { app, method: 'POST', csrf: true, body: b }))
		.data;
export const updateCategory = async (id: string, b: CategoryInput) =>
	(
		await request<{ id: string }>(`/admin/categories/${encodeURIComponent(id)}`, {
			app,
			method: 'PUT',
			csrf: true,
			body: b
		})
	).data;
export const deleteCategory = async (id: string) =>
	request(`/admin/categories/${encodeURIComponent(id)}`, { app, method: 'DELETE', csrf: true });
/** Tombol tambah/ubah kategori: hanya OPS_ADMIN/SUPER_ADMIN (API tetap menolak peran lain). */
export const canManageCategories = (role: string | null): boolean =>
	!!role && ['OPS_ADMIN', 'SUPER_ADMIN'].includes(role);

// ---- Pesanan (order-lifecycle-handover) ----
export interface AdminOrderRow {
	id: string;
	order_code: string;
	short_code: string;
	status: string;
	total_amount: number;
	store: { id: string; name: string };
	created_at: string;
	updated_at: string;
	stuck: boolean;
}

export interface AdminOrderDetail extends AdminOrderRow {
	items: Array<{ product_name: string; qty: number; unit_price: number; line_total: number }>;
	timeline: Array<{
		from: string | null;
		to: string;
		actor: string;
		reason: string | null;
		at: string;
	}>;
}

export async function listAdminOrders(
	f: { status?: string; stuck?: boolean; cursor?: string } = {}
): Promise<{ rows: AdminOrderRow[]; nextCursor: string | null }> {
	const q = new URLSearchParams();
	if (f.status) q.set('status', f.status);
	if (f.stuck) q.set('stuck', 'true');
	if (f.cursor) q.set('cursor', f.cursor);
	const r = await request<AdminOrderRow[]>(`/admin/orders${q.size ? `?${q}` : ''}`, { app });
	return { rows: r.data, nextCursor: (r.meta?.next_cursor as string | null | undefined) ?? null };
}
export const getAdminOrder = async (id: string): Promise<AdminOrderDetail> =>
	(await request<AdminOrderDetail>(`/admin/orders/${encodeURIComponent(id)}`, { app })).data;
export const forceCancelOrder = async (id: string, reason: string): Promise<void> => {
	await request(`/admin/orders/${encodeURIComponent(id)}/force-cancel`, {
		app,
		method: 'POST',
		csrf: true,
		body: { reason }
	});
};
/** Peran yang boleh batalkan paksa (sama dengan izin server ForceCancelOrder). */
export const canForceCancel = (role: string | null): boolean =>
	!!role && ['OPS_ADMIN', 'DISPUTE_MEDIATOR', 'SUPER_ADMIN'].includes(role);

// ---- Sengketa dan refund (disputes-refunds) ----
import type { AdminDisputeDetail, DisputeRow } from './disputes';
export type { AdminDisputeDetail, DisputeRow } from './disputes';

export async function listAdminDisputes(
	f: { status?: string; queue?: boolean; cursor?: string } = {}
): Promise<{ rows: DisputeRow[]; nextCursor: string | null }> {
	const q = new URLSearchParams();
	if (f.status) q.set('status', f.status);
	if (f.queue) q.set('queue', 'true');
	if (f.cursor) q.set('cursor', f.cursor);
	const r = await request<DisputeRow[]>(`/admin/disputes${q.size ? `?${q}` : ''}`, { app });
	return { rows: r.data, nextCursor: (r.meta?.next_cursor as string | null | undefined) ?? null };
}
export const getAdminDispute = async (id: string): Promise<AdminDisputeDetail> =>
	(await request<AdminDisputeDetail>(`/admin/disputes/${encodeURIComponent(id)}`, { app })).data;
export interface DecisionInput {
	decision: string;
	amount?: number;
	return_required?: boolean;
	note: string;
	false_claim?: boolean;
}
export const decideDispute = async (id: string, b: DecisionInput): Promise<void> => {
	await request(`/admin/disputes/${encodeURIComponent(id)}/decision`, {
		app,
		method: 'POST',
		csrf: true,
		body: b
	});
};
export const requestEvidence = async (id: string, to: string, message: string): Promise<void> => {
	await request(`/admin/disputes/${encodeURIComponent(id)}/request-evidence`, {
		app,
		method: 'POST',
		csrf: true,
		body: { to, message }
	});
};
export const markRefundDefaulted = async (refundId: string, note: string): Promise<void> => {
	await request(`/admin/refunds/${encodeURIComponent(refundId)}/mark-defaulted`, {
		app,
		method: 'POST',
		csrf: true,
		body: { note }
	});
};
export const forceRefund = async (refundId: string, note: string): Promise<void> => {
	await request(`/admin/refunds/${encodeURIComponent(refundId)}/force`, {
		app,
		method: 'POST',
		csrf: true,
		body: { note }
	});
};
export const reauthAdmin = async (password: string): Promise<void> => {
	await request('/auth/admin/reauth', { app, method: 'POST', csrf: true, body: { password } });
};
export const adminEvidenceUrl = async (id: string, mediaId: string): Promise<string> =>
	(
		await request<{ url: string }>(
			`/admin/disputes/${encodeURIComponent(id)}/evidence/${encodeURIComponent(mediaId)}/url`,
			{ app }
		)
	).data.url;
/** Peran yang boleh memutus sengketa (sama dengan izin server DecideDispute). */
export const canDecideDispute = (role: string | null): boolean =>
	!!role && ['DISPUTE_MEDIATOR', 'SUPER_ADMIN'].includes(role);

// buyer-profile-reviews-privacy: moderasi ulasan.
export interface ReviewRow {
	id: string;
	store_id: string;
	store_name: string;
	order_id: string;
	buyer_name: string;
	rating: number;
	comment: string | null;
	is_hidden: boolean;
	hidden_reason: string | null;
	created_at: string;
}
export async function listAdminReviews(
	f: { storeId?: string; hidden?: boolean; cursor?: string } = {}
): Promise<{ rows: ReviewRow[]; nextCursor: string | null }> {
	const q = new URLSearchParams();
	if (f.storeId) q.set('store_id', f.storeId);
	if (f.hidden !== undefined) q.set('hidden', String(f.hidden));
	if (f.cursor) q.set('cursor', f.cursor);
	const r = await request<ReviewRow[]>(`/admin/reviews${q.size ? `?${q}` : ''}`, { app });
	return { rows: r.data, nextCursor: (r.meta?.next_cursor as string | null | undefined) ?? null };
}
export const hideReview = async (id: string, reason?: string): Promise<void> => {
	await request(`/admin/reviews/${encodeURIComponent(id)}/hide`, {
		app,
		method: 'POST',
		csrf: true,
		body: reason ? { reason } : {}
	});
};
export const unhideReview = async (id: string): Promise<void> => {
	await request(`/admin/reviews/${encodeURIComponent(id)}/unhide`, {
		app,
		method: 'POST',
		csrf: true,
		body: {}
	});
};

// ---- Flag fraud (fraud-reputation; admin-console A79) ----
export type FraudFlagStatus = 'OPEN' | 'REVIEWED';
export interface FraudFlagRow {
	id: string;
	kind: string;
	subject_type: string;
	subject_id: string;
	/** Hitungan/ID hasil pola (mis. `{ cancels_24h: 6, accounts: 3 }`); tanpa data kontak. */
	detail: Record<string, string | number | boolean | null>;
	status: FraudFlagStatus;
	created_at: string;
}

export async function listFraudFlags(
	f: { status?: FraudFlagStatus; kind?: string } = {}
): Promise<FraudFlagRow[]> {
	const q = new URLSearchParams();
	for (const [k, v] of Object.entries(f)) if (v) q.set(k, v);
	const qs = q.size ? `?${q}` : '';
	return (await request<FraudFlagRow[]>(`/admin/fraud-flags${qs}`, { app })).data;
}
