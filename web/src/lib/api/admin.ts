import { request } from './client';

const app = 'web-admin' as const;
const MFA_KEY = 'ddk_mfa';

export interface MfaChallenge {
	mfa_token: string;
	totp_enrollment_required: boolean;
	totp_secret: string | null;
	otpauth_uri: string | null;
}
export interface AdminSession {
	csrf_token: string;
	expires_at: string;
	recovery_codes: string[];
	user: { id: string; email: string; full_name: string; admin_role: string };
}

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
	return r.data;
}

export async function logout(): Promise<void> {
	await request('/auth/admin/logout', { app, method: 'POST', csrf: true });
}
