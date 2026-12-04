import { test, expect } from '@playwright/test';
import { API, expectError, makeAdmin } from '../../support/api';

// auth-rbac-isolation-M03: mutasi admin tanpa/dengan X-CSRF-Token salah -> 403 CSRF_INVALID, tanpa perubahan.
test('M03 mutasi tanpa CSRF ditolak, sesi tetap hidup', async ({ request }) => {
  const a = await makeAdmin(request);
  const { 'X-CSRF-Token': _omit, ...noCsrf } = a.session;
  const res = await request.post(`${API}/auth/admin/logout`, { headers: noCsrf });
  await expectError(res, 403, 'CSRF_INVALID', 'Token keamanan tidak valid.');
  const wrong = await request.post(`${API}/auth/admin/logout`, { headers: { ...a.session, 'X-CSRF-Token': 'x'.repeat(64) } });
  await expectError(wrong, 403, 'CSRF_INVALID');
  expect((await request.get(`${API}/me`, { headers: a.session })).status()).toBe(200); // GET tidak butuh CSRF; sesi utuh

  const ok = await request.post(`${API}/auth/admin/logout`, { headers: a.session });
  expect(ok.status(), await ok.text()).toBe(204);
  await expectError(await request.get(`${API}/me`, { headers: a.session }), 401, 'UNAUTHENTICATED');
});

test('M03 token CSRF sesi lain tidak berlaku; cookie tanpa X-App-Id web-admin ditolak', async ({ request }) => {
  const a = await makeAdmin(request);
  const b = await makeAdmin(request);
  const cross = await request.post(`${API}/auth/admin/logout`, { headers: { ...a.session, 'X-CSRF-Token': b.csrf } });
  await expectError(cross, 403, 'CSRF_INVALID');
  const wrongApp = await request.get(`${API}/me`, { headers: { ...a.session, 'X-App-Id': 'com.daridanke.seller' } });
  await expectError(wrongApp, 401, 'UNAUTHENTICATED');
});
