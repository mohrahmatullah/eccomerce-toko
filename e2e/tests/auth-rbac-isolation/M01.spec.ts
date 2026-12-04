import { test, expect } from '@playwright/test';
import { API, bearer, expectError, registerBuyer, registerSeller, sql } from '../../support/api';

// auth-rbac-isolation-M01: IDOR sesi -> 404 NOT_FOUND, data akun lain utuh.
test('M01 mencabut sesi milik orang lain -> 404 dan sesi itu tetap aktif', async ({ request }) => {
  const a = await registerSeller(request);
  const b = await registerBuyer(request);
  const bDevice = sql(`SELECT id FROM devices WHERE user_id='${b.user.id}'`);

  const res = await request.delete(`${API}/me/sessions/${bDevice}`, { headers: { ...a.headers, ...bearer(a.access_token) } });
  await expectError(res, 404, 'NOT_FOUND', 'Data tidak ditemukan.');

  expect(sql(`SELECT count(*) FROM refresh_tokens WHERE user_id='${b.user.id}' AND revoked_at IS NULL`)).toBe('1');
  expect((await request.get(`${API}/me`, { headers: { ...b.headers, ...bearer(b.access_token) } })).status()).toBe(200);
});

test('M01 daftar sesi hanya memuat sesi sendiri', async ({ request }) => {
  const a = await registerBuyer(request);
  const b = await registerBuyer(request);
  const rows = (await (await request.get(`${API}/me/sessions`, { headers: { ...a.headers, ...bearer(a.access_token) } })).json()).data as Array<{ id: string }>;
  const bDevice = sql(`SELECT id FROM devices WHERE user_id='${b.user.id}'`);
  expect(rows.map((r) => r.id)).not.toContain(bDevice);
  expect(rows).toHaveLength(1);
});
