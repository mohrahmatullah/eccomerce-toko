import { test, expect } from '@playwright/test';
import { API, ADMIN_PASSWORD, adminHeaders, cookiesFrom, makeAdmin, sql, totp } from '../../support/api';

// auth-rbac-isolation-C05 (lapis API): email+password lalu TOTP -> sesi cookie HttpOnly, tanpa token di body.
test('C05 login admin dua langkah dengan pendaftaran TOTP pertama', async ({ request }) => {
  const a = await makeAdmin(request);
  expect(a.recoveryCodes).toHaveLength(8);
  expect(sql(`SELECT totp_enabled FROM users WHERE id='${a.id}'`)).toBe('t');
  // rahasia TOTP tersimpan terenkripsi, bukan base32 polos
  expect(sql(`SELECT position('${a.secret}'::bytea IN totp_secret_enc) FROM users WHERE id='${a.id}'`)).toBe('0');

  const me = await request.get(`${API}/me`, { headers: a.session });
  expect(me.status(), await me.text()).toBe(200);
  expect((await me.json()).data).toMatchObject({ id: a.id, role: 'ADMIN' });
  expect(sql(`SELECT count(*) FROM admin_audit_logs WHERE admin_id='${a.id}' AND action='ADMIN_LOGIN'`)).toBe('1');
});

test('C05 cookie sesi HttpOnly+Secure+SameSite=Strict, body tanpa token sesi, login berikutnya tanpa pendaftaran', async ({ request }) => {
  const a = await makeAdmin(request);
  const headers = adminHeaders();
  const login = await request.post(`${API}/auth/admin/login`, { headers, data: { email: a.email, password: ADMIN_PASSWORD } });
  const l = (await login.json()).data;
  expect(l.totp_enrollment_required).toBe(false);
  expect(l.totp_secret).toBeNull();
  const verify = await request.post(`${API}/auth/admin/mfa/verify`, {
    headers,
    data: { mfa_token: l.mfa_token, code: totp(a.secret, 1) }, // langkah berikutnya: kode langkah ini sudah terpakai (anti-replay)
  });
  expect(verify.status(), await verify.text()).toBe(200);
  const setCookie = verify.headersArray().filter((h) => h.name.toLowerCase() === 'set-cookie').map((h) => h.value);
  const sess = setCookie.find((c) => c.startsWith('ddk_admin='))!;
  expect(sess).toMatch(/HttpOnly/);
  expect(sess).toMatch(/Secure/);
  expect(sess).toMatch(/SameSite=Strict/);
  expect(sess).toMatch(/Max-Age=28800/);
  const csrfCookie = setCookie.find((c) => c.startsWith('ddk_csrf='))!;
  expect(csrfCookie).not.toMatch(/HttpOnly/);
  const raw = await verify.text();
  expect(raw).not.toContain(cookiesFrom(verify).ddk_admin);
  expect(raw).not.toMatch(/access_token|refresh_token/);
  expect((await verify.json()).data.recovery_codes).toEqual([]);
});

test('C05 mfa_token tidak sah / kedaluwarsa ditolak; TOTP replay ditolak', async ({ request }) => {
  const a = await makeAdmin(request);
  const headers = adminHeaders();
  const bad = await request.post(`${API}/auth/admin/mfa/verify`, { headers, data: { mfa_token: 'a.b', code: '123456' } });
  expect(bad.status()).toBe(401);
  const login = await request.post(`${API}/auth/admin/login`, { headers, data: { email: a.email, password: ADMIN_PASSWORD } });
  const l = (await login.json()).data;
  const replay = await request.post(`${API}/auth/admin/mfa/verify`, { headers, data: { mfa_token: l.mfa_token, code: totp(a.secret) } });
  expect(replay.status()).toBe(401); // kode langkah ini sudah dipakai saat pendaftaran
  expect((await replay.json()).error.message).toBe('Kode verifikasi salah.');
  const tampered = l.mfa_token.slice(0, -2) + 'AA';
  const t = await request.post(`${API}/auth/admin/mfa/verify`, { headers, data: { mfa_token: tampered, code: totp(a.secret, 1) } });
  expect(t.status()).toBe(401);
});

test('C05 login admin hanya dari web-admin dan hanya akun admin', async ({ request }) => {
  const a = await makeAdmin(request);
  const wrongApp = await request.post(`${API}/auth/admin/login`, {
    headers: { ...adminHeaders(), 'X-App-Id': 'com.daridanke.buyer' },
    data: { email: a.email, password: ADMIN_PASSWORD },
  });
  expect(wrongApp.status()).toBe(403);
  const wrongPw = await request.post(`${API}/auth/admin/login`, { headers: adminHeaders(), data: { email: a.email, password: 'salah-besar-1' } });
  expect(wrongPw.status()).toBe(401);
  const unknown = await request.post(`${API}/auth/admin/login`, { headers: adminHeaders(), data: { email: 'tidak-ada@example.test', password: 'salah-besar-1' } });
  expect(unknown.status()).toBe(401);
  expect((await unknown.json()).error.message).toBe((await wrongPw.json()).error.message);
});
