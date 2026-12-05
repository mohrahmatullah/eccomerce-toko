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
async function authed<T>(path: string, method = 'GET'): Promise<T> {
	const t = readTokens();
	if (!t) throw new ApiError(401, 'UNAUTHENTICATED', 'Autentikasi diperlukan.');
	try {
		return (await request<T>(path, { app, method, token: t.access_token })).data;
	} catch (e) {
		if (!(e instanceof ApiError) || e.status !== 401) throw e;
		try {
			const r = await request<Tokens>('/auth/seller/refresh', {
				app,
				body: { refresh_token: t.refresh_token }
			});
			writeTokens(r.data);
			return (await request<T>(path, { app, method, token: r.data.access_token })).data;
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
