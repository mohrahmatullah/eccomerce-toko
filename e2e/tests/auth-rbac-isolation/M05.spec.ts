import { test, expect } from '@playwright/test';
import { API, expectError, makeAdmin, sql } from '../../support/api';

const KEY = 'seller_address_visible_days';
const value = () => sql(`SELECT value FROM system_settings WHERE key='${KEY}'`);

// auth-rbac-isolation-M05: aksi sensitif butuh re-auth; peran tidak cukup -> FORBIDDEN_ROLE.
test('M05 ubah setting tanpa re-auth -> 401, setelah re-auth -> 200', async ({ request }) => {
  const a = await makeAdmin(request);
  const before = value();
  sql(`UPDATE users SET reauth_at = now() - interval '1 hour' WHERE id='${a.id}'`); // di luar jendela
  const put = (v: unknown, headers = a.session) => request.put(`${API}/admin/settings/${KEY}`, { headers, data: { value: v } });

  await expectError(await put(9), 401, 'UNAUTHENTICATED', 'Autentikasi ulang diperlukan.');
  expect(value()).toBe(before);

  const bad = await request.post(`${API}/auth/admin/reauth`, { headers: a.session, data: { password: 'salah-besar-1' } });
  expect(bad.status()).toBe(401);
  const re = await request.post(`${API}/auth/admin/reauth`, { headers: a.session, data: { password: a.password } });
  expect(re.status(), await re.text()).toBe(204);

  const out = await put(99);
  await expectError(out, 400, 'VALIDATION_ERROR'); // di luar rentang 1..30
  const ok = await put(9);
  expect(ok.status(), await ok.text()).toBe(200);
  expect(value()).toBe('9');
  expect(await put(7)).toBeTruthy(); // pulihkan
  expect(value()).toBe(before);

  const { 'X-CSRF-Token': _x, ...noCsrf } = a.session;
  await expectError(await put(9, noCsrf), 403, 'CSRF_INVALID');
  await expectError(await request.put(`${API}/admin/settings/tidak_ada`, { headers: a.session, data: { value: 1 } }), 404, 'NOT_FOUND');
});

test('M05 SUPPORT_VIEWER dan OPS_ADMIN tidak boleh mengubah setting', async ({ request }) => {
  for (const role of ['SUPPORT_VIEWER', 'OPS_ADMIN', 'DISPUTE_MEDIATOR'] as const) {
    const a = await makeAdmin(request, role);
    const before = value();
    const res = await request.put(`${API}/admin/settings/${KEY}`, { headers: a.session, data: { value: 11 } });
    await expectError(res, 403, 'FORBIDDEN_ROLE', 'Anda tidak memiliki akses.');
    expect(value()).toBe(before);
  }
});

test('M05 tanpa sesi admin -> 401 dan sesi penjual tidak bisa memakai rute admin', async ({ request }) => {
  const res = await request.put(`${API}/admin/settings/${KEY}`, { headers: { 'X-App-Id': 'web-admin' }, data: { value: 9 } });
  await expectError(res, 401, 'UNAUTHENTICATED');
});
