import { ApiError, request } from './client';
import type { components } from './schema';

type Schemas = components['schemas'];
export type AuthUser = Schemas['AuthUser'];
export type Tokens = Pick<Schemas['AuthSession'], 'access_token' | 'refresh_token'>;
export type SessionItem = Schemas['SessionItem'];
export type LoginResult = { kind: 'session' } | { kind: 'otp'; resendAfterSec: number };

const KEY = 'ddk_session';
const app = 'web-seller' as const;

export function readTokens(): Tokens | null {
	const raw = localStorage.getItem(KEY);
	if (!raw) return null;
	try {
		const t = JSON.parse(raw) as Tokens;
		return t.access_token && t.refresh_token ? t : null;
	} catch {
		return null;
	}
}
const writeTokens = (t: Tokens) =>
	localStorage.setItem(
		KEY,
		JSON.stringify({ access_token: t.access_token, refresh_token: t.refresh_token })
	);
export const clearTokens = () => localStorage.removeItem(KEY);

export async function login(
	phone: string,
	password: string,
	otp_code?: string
): Promise<LoginResult> {
	const r = await request<Tokens & { otp_required?: boolean; resend_after_sec?: number }>(
		'/auth/seller/login',
		{
			app,
			body: { phone, password, otp_code: otp_code || null }
		}
	);
	if (r.status === 202) return { kind: 'otp', resendAfterSec: r.data.resend_after_sec ?? 60 };
	writeTokens(r.data);
	return { kind: 'session' };
}

export async function requestResetOtp(phone: string): Promise<void> {
	await request('/auth/seller/otp/request', { app, body: { phone, purpose: 'RESET_PASSWORD' } });
}

export async function resetPassword(
	phone: string,
	otp_code: string,
	new_password: string
): Promise<void> {
	await request('/auth/seller/password/reset', { app, body: { phone, otp_code, new_password } });
}

/** Panggilan terautentikasi; satu kali refresh (rotasi) bila access token kedaluwarsa. */
async function authed<T>(path: string, method = 'GET', body?: unknown): Promise<T> {
	const t = readTokens();
	if (!t) throw new ApiError(401, 'UNAUTHENTICATED', 'Autentikasi diperlukan.');
	try {
		return (await request<T>(path, { app, method, token: t.access_token, body })).data;
	} catch (e) {
		if (!(e instanceof ApiError) || e.status !== 401) throw e;
		try {
			const r = await request<Tokens>('/auth/seller/refresh', {
				app,
				body: { refresh_token: t.refresh_token }
			});
			writeTokens(r.data);
			return (await request<T>(path, { app, method, token: r.data.access_token, body })).data;
		} catch (e2) {
			clearTokens();
			throw e2;
		}
	}
}

/** Tautan WA `/o/{short_code}`: 200 `{order_id}` bila pesanan milik toko ini; 404 NOT_FOUND selain itu. */
export const resolveOrder = (shortCode: string) =>
	authed<{ order_id: string }>(`/seller/orders/resolve/${encodeURIComponent(shortCode)}`);

export const listSessions = () => authed<SessionItem[]>('/me/sessions');
export const revokeSession = (id: string) =>
	authed<unknown>(`/me/sessions/${encodeURIComponent(id)}`, 'DELETE');

export async function logout(): Promise<void> {
	const t = readTokens();
	clearTokens();
	if (t)
		await request('/auth/seller/logout', { app, token: t.access_token, method: 'POST' }).catch(
			() => undefined
		);
}

// ---- Toko (store-onboarding-kyc 5.2) ----
export type StoreStatus = 'PENDING_REVIEW' | 'ACTIVE' | 'REJECTED' | 'SUSPENDED';

export interface MyStore {
	id: string;
	name: string;
	status: StoreStatus;
	status_reason: string | null;
	delivery_radius_m: number;
	open_manual: boolean;
	closed_until: string | null;
	open_effective: boolean;
	offline: boolean;
	location_pending: boolean;
	/** Ditutup otomatis karena pesanan terlewat beruntun; hilang saat penjual membuka lagi. */
	auto_closed?: boolean;
}

export interface OnboardingPayload {
	name: string;
	description: string;
	address_text: string;
	location: { lat: number; lng: number };
	radius_m: number;
	ktp_nik: string;
	media: { ktp: string; selfie_ktp: string; store_front: string };
	accept_partner_terms: boolean;
}

export interface Draft {
	step: number;
	data: Record<string, unknown>;
}

export const getMyStore = () => authed<MyStore>('/seller/store');
export const getDraft = () => authed<Draft | null>('/seller/store/onboarding/draft');
export const saveDraft = (d: Draft) => authed<unknown>('/seller/store/onboarding/draft', 'PUT', d);
/** Titik + sinyal fix yang dinilai server (web tidak punya sinyal mock: `is_mock` false). */
const gpsFix = (lat: number, lng: number) => ({
	lat,
	lng,
	accuracy_m: 10,
	is_mock: false,
	provider: 'web',
	captured_at: new Date().toISOString()
});

export const submitOnboarding = (p: OnboardingPayload) =>
	authed<{ store_id: string }>('/seller/store/onboarding', 'POST', {
		...p,
		location: gpsFix(p.location.lat, p.location.lng)
	});
export const setOpen = (open: boolean, closed_until?: string) =>
	authed<unknown>('/seller/store/open', 'PUT', closed_until ? { open, closed_until } : { open });
export const setRadius = (radius_m: number) =>
	authed<unknown>('/seller/store/radius', 'PUT', { radius_m });
export type FeeMode = 'FREE' | 'FLAT' | 'TIERED';
export interface FeeTier {
	up_to_m: number;
	fee: number;
}
export const setDeliveryFee = (b: {
	fee_mode: FeeMode;
	fee_flat?: number;
	fee_tiers?: FeeTier[];
}) => authed<{ fee_mode: FeeMode }>('/seller/store/delivery-fee', 'PUT', b);
export const requestLocationChange = (lat: number, lng: number) =>
	authed<{ status: string }>('/seller/store/location', 'PUT', gpsFix(lat, lng));

/** SHA-256 hex isi berkas (diminta server pada presign untuk memastikan berkas yang diunggah sama). */
export async function sha256Hex(file: Blob): Promise<string> {
	const buf = await crypto.subtle.digest('SHA-256', await file.arrayBuffer());
	return [...new Uint8Array(buf)].map((b) => b.toString(16).padStart(2, '0')).join('');
}

/** Unggah berkas KYC: presign, POST multipart ke storage, lalu complete. Mengembalikan `media_id` terverifikasi. */
export async function uploadMedia(
	file: File,
	purpose: 'KTP' | 'SELFIE' | 'STORE' | 'PRODUCT' | 'DELIVERY_FAIL' | 'HANDOVER' | 'DISPUTE_PHOTO'
): Promise<string> {
	const presign = await authed<{
		media_id: string;
		upload_url: string;
		headers: Record<string, string>;
	}>('/seller/media/presign', 'POST', {
		purpose,
		mime_type: file.type,
		size_bytes: file.size,
		sha256: await sha256Hex(file)
	});
	const form = new FormData();
	for (const [k, v] of Object.entries(presign.headers)) form.append(k, v);
	form.append('file', file);
	const up = await fetch(presign.upload_url, { method: 'POST', body: form });
	if (!up.ok) throw new ApiError(up.status, 'UPLOAD_FAILED', 'Unggah berkas gagal. Coba lagi.');
	const done = await authed<{ verified: boolean }>(
		`/seller/media/${encodeURIComponent(presign.media_id)}/complete`,
		'POST'
	);
	if (!done.verified)
		throw new ApiError(
			422,
			'MEDIA_NOT_VERIFIED',
			'Berkas tidak lolos pemeriksaan. Gunakan foto lain.'
		);
	return presign.media_id;
}

// ---- Produk (catalog-products) ----
export type Unit =
	'pcs' | 'kg' | 'gram' | 'ikat' | 'porsi' | 'bungkus' | 'liter' | 'pack' | 'lusin';
export const UNITS: Unit[] = [
	'pcs',
	'kg',
	'gram',
	'ikat',
	'porsi',
	'bungkus',
	'liter',
	'pack',
	'lusin'
];

export interface Product {
	id: string;
	name: string;
	description: string | null;
	category_id: string;
	/** Rupiah bulat. */
	price: number;
	unit: Unit;
	qty_step: number;
	min_qty: number;
	max_qty_per_order: number | null;
	track_stock: boolean;
	stock: number;
	/** Turunan: stok dilacak dan habis. */
	sold_out: boolean;
	status: 'ACTIVE' | 'INACTIVE';
	moderation_flag: boolean;
	images: Array<{ media_id: string; sort_order: number }>;
}

export interface ProductInput {
	name: string;
	description?: string;
	category_id: string;
	price: number;
	unit: Unit;
	qty_step: number;
	min_qty: number;
	track_stock: boolean;
	stock: number;
	status: 'ACTIVE' | 'INACTIVE';
	media_ids: string[];
}

export interface CategoryNode {
	id: string;
	name: string;
	children?: CategoryNode[];
}

export async function listProducts(
	f: { q?: string; status?: string; cursor?: string } = {}
): Promise<{ rows: Product[]; nextCursor: string | null }> {
	const q = new URLSearchParams();
	for (const [k, v] of Object.entries(f)) if (v) q.set(k, v);
	const t = readTokens();
	if (!t) throw new ApiError(401, 'UNAUTHENTICATED', 'Autentikasi diperlukan.');
	const r = await request<Product[]>(`/seller/products${q.size ? `?${q}` : ''}`, {
		app,
		token: t.access_token
	});
	return { rows: r.data, nextCursor: (r.meta?.next_cursor as string | null | undefined) ?? null };
}
export const getProduct = (id: string) =>
	authed<Product>(`/seller/products/${encodeURIComponent(id)}`);
export const createProduct = (b: ProductInput) =>
	authed<{ product: Product; message?: string }>('/seller/products', 'POST', b);
export const updateProduct = (id: string, b: ProductInput) =>
	authed<{ product: Product; message?: string }>(
		`/seller/products/${encodeURIComponent(id)}`,
		'PUT',
		b
	);
export const deleteProduct = (id: string) =>
	authed<unknown>(`/seller/products/${encodeURIComponent(id)}`, 'DELETE');
export const setStock = (id: string, stock: number) =>
	authed<{ id: string; stock: number }>(
		`/seller/products/${encodeURIComponent(id)}/stock`,
		'PATCH',
		{ stock }
	);
export const setProductsStatus = (ids: string[], status: 'ACTIVE' | 'INACTIVE') =>
	authed<{ updated: number }>('/seller/products/status', 'PATCH', { ids, status });
export const publicCategories = async (): Promise<CategoryNode[]> =>
	(await request<CategoryNode[]>('/public/categories', { app })).data;

// ---- Pesanan (order-lifecycle-handover) ----
export interface OrderRow {
	id: string;
	order_code: string;
	short_code: string;
	status: string;
	version: number;
	total_amount: number;
	items_count: number;
	distance_m: number;
	expires_at: string | null;
	created_at: string;
	is_final: boolean;
}
export interface OrderItem {
	product_name: string;
	unit: string;
	qty: number;
	unit_price: number;
	line_total: number;
	note: string | null;
}
export interface TimelineEntry {
	from: string | null;
	to: string;
	actor: string;
	reason: string | null;
	at: string;
}
export interface SellerOrder extends OrderRow {
	recipient_name?: string;
	recipient_phone?: string;
	recipient_phone_masked?: string;
	address_text?: string;
	address_hidden?: boolean;
	address_summary?: string;
	buyer_note: string | null;
	seller_distance_m: number | null;
	waited_minutes: number | null;
	delivery_failed_min_wait_min: number;
	handover_max_distance_m: number;
	handover: {
		expires_at: string;
		attempts_left: number;
		locked_until: string | null;
		verified_at: string | null;
		reissue_count: number;
	} | null;
	items: OrderItem[];
	timeline: TimelineEntry[];
}
export interface ChatMessage {
	id: number;
	mine: boolean;
	body: string;
	at: string;
}

export async function listOrders(
	f: { status?: string; from?: string; to?: string; cursor?: string } = {}
): Promise<{ rows: OrderRow[]; nextCursor: string | null }> {
	const q = new URLSearchParams();
	for (const [k, v] of Object.entries(f)) if (v) q.set(k, v);
	const t = readTokens();
	if (!t) throw new ApiError(401, 'UNAUTHENTICATED', 'Autentikasi diperlukan.');
	const r = await request<OrderRow[]>(`/seller/orders${q.size ? `?${q}` : ''}`, {
		app,
		token: t.access_token
	});
	return { rows: r.data, nextCursor: (r.meta?.next_cursor as string | null | undefined) ?? null };
}
const oid = (id: string) => encodeURIComponent(id);
export const getOrder = (id: string) => authed<SellerOrder>(`/seller/orders/${oid(id)}`);
export const acceptOrder = (id: string, version: number) =>
	authed<unknown>(`/seller/orders/${oid(id)}/accept`, 'POST', { version });
export const rejectOrder = (id: string, reason_code: string, reason_text?: string) =>
	authed<unknown>(`/seller/orders/${oid(id)}/reject`, 'POST', { reason_code, reason_text });
export const cancelOrder = (id: string, reason_code: string, reason_text?: string) =>
	authed<unknown>(`/seller/orders/${oid(id)}/cancel`, 'POST', { reason_code, reason_text });
export const markPreparing = (id: string) =>
	authed<unknown>(`/seller/orders/${oid(id)}/preparing`, 'POST', {});
export const dispatchOrder = (id: string, lat: number, lng: number) =>
	authed<unknown>(`/seller/orders/${oid(id)}/dispatch`, 'POST', { gps: gpsFix(lat, lng) });
export const reportLocation = (id: string, lat: number, lng: number) =>
	authed<unknown>(`/seller/orders/${oid(id)}/location`, 'POST', { gps: gpsFix(lat, lng) });
export const deliverOrder = (
	id: string,
	b: { pin: string; lat: number; lng: number; override_reason?: string }
) =>
	authed<unknown>(`/seller/orders/${oid(id)}/deliver`, 'POST', {
		pin: b.pin,
		gps: gpsFix(b.lat, b.lng),
		...(b.override_reason ? { override_reason: b.override_reason } : {})
	});
export const reissuePin = (id: string) =>
	authed<unknown>(`/seller/orders/${oid(id)}/handover/reissue`, 'POST', {});
export const deliveryFailed = (
	id: string,
	b: { lat: number; lng: number; note: string; photo_media_id: string; contact_attempts: number }
) =>
	authed<unknown>(`/seller/orders/${oid(id)}/delivery-failed`, 'POST', {
		gps: gpsFix(b.lat, b.lng),
		note: b.note,
		photo_media_id: b.photo_media_id,
		contact_attempts: b.contact_attempts
	});
export const orderMessages = (id: string) =>
	authed<ChatMessage[]>(`/seller/orders/${oid(id)}/messages`);
export const postOrderMessage = (id: string, body: string) =>
	authed<unknown>(`/seller/orders/${oid(id)}/messages`, 'POST', { body });

/** Unduh CSV (token di header, jadi lewat fetch lalu Blob). */
export async function exportOrdersCsv(): Promise<Blob> {
	const t = readTokens();
	if (!t) throw new ApiError(401, 'UNAUTHENTICATED', 'Autentikasi diperlukan.');
	const res = await fetch('/api/v1/seller/orders/export.csv', {
		headers: { Authorization: `Bearer ${t.access_token}`, 'X-App-Id': 'web-seller' }
	});
	if (!res.ok) throw new ApiError(res.status, 'EXPORT_FAILED', 'Ekspor gagal. Coba lagi.');
	return res.blob();
}

// ---- Sengketa dan refund (disputes-refunds) ----
import type { DisputeDetail, DisputeRow } from './disputes';
export type { DisputeDetail, DisputeRow } from './disputes';

export async function listDisputes(
	f: { status?: string; cursor?: string } = {}
): Promise<{ rows: DisputeRow[]; nextCursor: string | null }> {
	const q = new URLSearchParams();
	for (const [k, v] of Object.entries(f)) if (v) q.set(k, v);
	const t = readTokens();
	if (!t) throw new ApiError(401, 'UNAUTHENTICATED', 'Autentikasi diperlukan.');
	const r = await request<DisputeRow[]>(`/seller/disputes${q.size ? `?${q}` : ''}`, {
		app,
		token: t.access_token
	});
	return { rows: r.data, nextCursor: (r.meta?.next_cursor as string | null | undefined) ?? null };
}
export const getDispute = (id: string) =>
	authed<DisputeDetail>(`/seller/disputes/${encodeURIComponent(id)}`);
export const respondDispute = (
	id: string,
	b: { action: 'ACCEPT' | 'CONTEST'; message?: string; media_ids?: string[] }
) => authed<{ status: string }>(`/seller/disputes/${encodeURIComponent(id)}/respond`, 'POST', b);
export const markRefundPaid = (refundId: string, b: { note: string; proof_media_id?: string }) =>
	authed<{ status: string }>(
		`/seller/refunds/${encodeURIComponent(refundId)}/mark-paid`,
		'POST',
		b
	);
export const returnPickedUp = (id: string) =>
	authed<unknown>(`/seller/disputes/${encodeURIComponent(id)}/return-picked-up`, 'POST', {});
export const sellerEvidenceUrl = async (id: string, mediaId: string): Promise<string> =>
	(
		await authed<{ url: string }>(
			`/seller/disputes/${encodeURIComponent(id)}/evidence/${encodeURIComponent(mediaId)}/url`
		)
	).url;

// ---- Strike dan reputasi (fraud-reputation) ----
export type StrikeRow = {
	id: string;
	code: string;
	reason: string | null;
	points: number;
	order_id: string | null;
	created_at: string;
	expires_at: string;
	active: boolean;
};
export type StrikeSummary = {
	items: StrikeRow[];
	active_in_window: number;
	warn_threshold: number;
	suspend_threshold: number;
	warning: boolean;
};
export const getStrikes = () => authed<StrikeSummary>('/seller/strikes');
export const submitAppeal = (reason: string) =>
	authed<{ id: string; status: string }>('/me/appeals', 'POST', { reason });

// ---- Dasbor dan notifikasi (seller-landing-dashboard) ----
export type DashboardPeriod = 'today' | '7d' | '30d';
export type Dashboard = {
	store_status: 'NONE' | StoreStatus;
	store_name?: string;
	orders_today: number;
	cash_today: number;
	accept_rate: number | null;
	rating: number | null;
	active_strikes: number;
	warnings: { code: string; message: string }[];
	period: DashboardPeriod;
};
export const getDashboard = (period: DashboardPeriod = 'today') =>
	authed<Dashboard>(`/seller/dashboard?period=${period}`);

export type NotificationRow = {
	id: string;
	title: string;
	template: string;
	order_id: string | null;
	created_at: string;
	read: boolean;
};
export const listNotifications = () => authed<NotificationRow[]>('/seller/notifications?limit=50');
export const markNotificationRead = (id: string) =>
	authed<{ id: string; read: boolean }>(
		`/seller/notifications/${encodeURIComponent(id)}/read`,
		'POST',
		{}
	);
export const subscribeWebPush = (endpoint: string, keys: { p256dh: string; auth: string }) =>
	authed<unknown>('/seller/web-push/subscribe', 'POST', { endpoint, keys });
