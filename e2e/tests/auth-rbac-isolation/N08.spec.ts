import { test, expect } from '@playwright/test';
import { API, bearer, clientHeaders, expectError, makeAdmin, registerBuyer, registerSeller } from '../../support/api';

// auth-rbac-isolation-N08: token role/aplikasi lain di grup rute terproteksi -> 403 AUDIENCE_MISMATCH.
test('N08 token buyer di /seller/orders -> FORBIDDEN_ROLE (rute penjual memetakan audience salah ke peran)', async ({ request }) => {
  const b = await registerBuyer(request);
  const res = await request.get(`${API}/seller/orders`, { headers: { ...b.headers, ...bearer(b.access_token) } });
  const body = await expectError(res, 403, 'FORBIDDEN_ROLE', 'Anda tidak memiliki akses.');
  expect((body as unknown as { data?: unknown }).data).toBeUndefined();
});

test('N08 token seller di /buyer/* dan /admin/*, token buyer di /admin/*', async ({ request }) => {
  const s = await registerSeller(request);
  const b = await registerBuyer(request);
  const sAuth = { ...s.headers, ...bearer(s.access_token) };
  const bAuth = { ...b.headers, ...bearer(b.access_token) };
  await expectError(await request.get(`${API}/buyer/wishlist`, { headers: sAuth }), 403, 'AUDIENCE_MISMATCH');
  await expectError(await request.get(`${API}/admin/dashboard/summary`, { headers: sAuth }), 403, 'AUDIENCE_MISMATCH');
  await expectError(await request.get(`${API}/admin/dashboard/summary`, { headers: bAuth }), 403, 'AUDIENCE_MISMATCH');
  await expectError(await request.post(`${API}/seller/orders/00000000-0000-4000-8000-000000000000/accept`, { headers: bAuth }), 403, 'FORBIDDEN_ROLE');
});

test('N08 sesi admin (cookie) bukan kredensial di /buyer/* dan /seller/*', async ({ request }) => {
  const a = await makeAdmin(request);
  await expectError(await request.get(`${API}/buyer/wishlist`, { headers: a.session }), 401, 'UNAUTHENTICATED');
  await expectError(await request.get(`${API}/seller/orders`, { headers: a.session }), 401, 'UNAUTHENTICATED');
});

test('N08 tanpa kredensial -> 401 di semua grup', async ({ request }) => {
  for (const [path, app] of [['/seller/orders', 'com.daridanke.seller'], ['/buyer/wishlist', 'com.daridanke.buyer'], ['/admin/dashboard/summary', 'web-admin']] as const) {
    await expectError(await request.get(`${API}${path}`, { headers: clientHeaders({ app }) }), 401, 'UNAUTHENTICATED');
  }
});

test('N08 role dan audience cocok lolos guard (rute ada -> 200; rute yang belum ada -> NOT_FOUND, bukan 401/403)', async ({ request }) => {
  const b = await registerBuyer(request);
  const s = await registerSeller(request);
  const a = await makeAdmin(request);
  await expectError(await request.get(`${API}/buyer/wishlist`, { headers: { ...b.headers, ...bearer(b.access_token) } }), 404, 'NOT_FOUND');
  expect((await request.get(`${API}/seller/orders`, { headers: { ...s.headers, ...bearer(s.access_token) } })).status()).toBe(200);
  expect((await request.get(`${API}/admin/dashboard/summary`, { headers: a.session })).status()).toBe(200);
});
