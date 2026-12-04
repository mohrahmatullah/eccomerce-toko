import { test, expect } from '@playwright/test';
import { API, ADMIN_PASSWORD, adminHeaders, expectError, makeAdmin, sql, totp } from '../../support/api';

// auth-rbac-isolation-N11 (lapis API): TOTP salah -> 401 "Kode verifikasi salah." tanpa sesi; 5 gagal -> terkunci.
test('N11 TOTP salah ditolak tanpa sesi lalu akun terkunci setelah 5 gagal', async ({ request }) => {
  const a = await makeAdmin(request);
  const headers = adminHeaders();
  const start = async () => {
    const r = await request.post(`${API}/auth/admin/login`, { headers, data: { email: a.email, password: ADMIN_PASSWORD } });
    return (await r.json()).data.mfa_token as string;
  };
  const before = sql(`SELECT count(*) FROM refresh_tokens WHERE user_id='${a.id}'`);
  const token = await start();
  for (let i = 0; i < 5; i++) {
    const r = await request.post(`${API}/auth/admin/mfa/verify`, { headers, data: { mfa_token: token, code: '000000' } });
    const body = await expectError(r, 401, 'UNAUTHENTICATED', 'Kode verifikasi salah.');
    expect(body.error.code).toBe('UNAUTHENTICATED');
    expect(r.headersArray().some((h) => h.name.toLowerCase() === 'set-cookie')).toBe(false);
  }
  expect(sql(`SELECT count(*) FROM refresh_tokens WHERE user_id='${a.id}'`)).toBe(before);
  const locked = await request.post(`${API}/auth/admin/mfa/verify`, { headers, data: { mfa_token: token, code: totp(a.secret, 1) } });
  await expectError(locked, 423, 'ACCOUNT_LOCKED');
  const loginLocked = await request.post(`${API}/auth/admin/login`, { headers, data: { email: a.email, password: ADMIN_PASSWORD } });
  await expectError(loginLocked, 423, 'ACCOUNT_LOCKED');
  expect(sql(`SELECT count(*) FROM admin_audit_logs WHERE admin_id='${a.id}' AND action='ADMIN_LOGIN_FAILED'`)).toBe('5');
});
