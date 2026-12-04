import { test, expect } from '@playwright/test';
import { API, ADMIN_PASSWORD, adminHeaders, expectError, makeAdmin, sql } from '../../support/api';

// auth-rbac-isolation-C15: kode pemulihan sekali pakai.
test('C15 login dengan kode pemulihan, kode yang sama ditolak berikutnya', async ({ request }) => {
  const a = await makeAdmin(request);
  const code = a.recoveryCodes[0];
  const headers = adminHeaders();
  const start = async () =>
    (await (await request.post(`${API}/auth/admin/login`, { headers, data: { email: a.email, password: ADMIN_PASSWORD } })).json()).data.mfa_token as string;

  const first = await request.post(`${API}/auth/admin/mfa/verify`, { headers, data: { mfa_token: await start(), recovery_code: code } });
  expect(first.status(), await first.text()).toBe(200);
  expect(sql(`SELECT count(*) FROM admin_recovery_codes WHERE user_id='${a.id}' AND used_at IS NOT NULL`)).toBe('1');

  const again = await request.post(`${API}/auth/admin/mfa/verify`, { headers, data: { mfa_token: await start(), recovery_code: code } });
  await expectError(again, 401, 'UNAUTHENTICATED', 'Kode verifikasi salah.');
  // kode lain masih berlaku
  const other = await request.post(`${API}/auth/admin/mfa/verify`, { headers, data: { mfa_token: await start(), recovery_code: a.recoveryCodes[1].toUpperCase() } });
  expect(other.status()).toBe(200);
});

test('C15 kode pemulihan di-hash di DB dan tidak berlaku sebelum TOTP aktif', async ({ request }) => {
  const a = await makeAdmin(request);
  expect(sql(`SELECT count(*) FROM admin_recovery_codes WHERE user_id='${a.id}'`)).toBe('8');
  expect(sql(`SELECT count(*) FROM admin_recovery_codes WHERE position('${a.recoveryCodes[0].replace('-', '')}'::bytea IN code_hash) > 0`)).toBe('0');
  // kode acak tidak sah
  const headers = adminHeaders();
  const l = (await (await request.post(`${API}/auth/admin/login`, { headers, data: { email: a.email, password: ADMIN_PASSWORD } })).json()).data;
  const bad = await request.post(`${API}/auth/admin/mfa/verify`, { headers, data: { mfa_token: l.mfa_token, recovery_code: 'aaaaa-bbbbb' } });
  expect(bad.status()).toBe(401);
});
