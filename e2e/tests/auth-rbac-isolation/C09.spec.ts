import { test, expect } from '@playwright/test';
import { API, bearer, expectError, loginNewDevice, registerSeller } from '../../support/api';

// auth-rbac-isolation-C09: penjual mencabut sesi perangkat lain -> refresh sesi itu gagal, hilang dari daftar.
test('C09 daftar dan cabut sesi sendiri', async ({ request }) => {
  const s = await registerSeller(request);
  const other = await loginNewDevice(request, s.phone, undefined, 'com.daridanke.seller', 'seller');
  const auth = { ...s.headers, ...bearer(s.access_token) };

  const list = await request.get(`${API}/me/sessions`, { headers: auth });
  expect(list.status(), await list.text()).toBe(200);
  const rows = (await list.json()).data as Array<{ id: string; current: boolean; platform: string; app_pkg: string }>;
  expect(rows).toHaveLength(2);
  expect(rows.filter((r) => r.current)).toHaveLength(1);
  expect(rows[0].app_pkg).toBe('com.daridanke.seller');
  const target = rows.find((r) => !r.current)!;

  const del = await request.delete(`${API}/me/sessions/${target.id}`, { headers: auth });
  expect(del.status(), await del.text()).toBe(204);

  const refresh = await request.post(`${API}/auth/seller/refresh`, { headers: other.headers, data: { refresh_token: other.refresh_token } });
  expect(refresh.status()).toBe(401);
  expect((await request.get(`${API}/me`, { headers: { ...other.headers, ...bearer(other.access_token) } })).status()).toBe(401);

  const after = (await (await request.get(`${API}/me/sessions`, { headers: auth })).json()).data as Array<{ id: string }>;
  expect(after.map((r) => r.id)).toEqual(rows.filter((r) => r.current).map((r) => r.id));
  expect((await request.get(`${API}/me`, { headers: auth })).status()).toBe(200); // sesi ini utuh
});

test('C09 tanpa token ditolak dan id bukan UUID -> 404', async ({ request }) => {
  const s = await registerSeller(request);
  await expectError(await request.get(`${API}/me/sessions`, { headers: s.headers }), 401, 'UNAUTHENTICATED');
  const res = await request.delete(`${API}/me/sessions/bukan-uuid`, { headers: { ...s.headers, ...bearer(s.access_token) } });
  await expectError(res, 404, 'NOT_FOUND');
});
