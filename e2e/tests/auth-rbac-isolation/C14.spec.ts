import { test, expect } from '@playwright/test';
import { API, TEST_PASSWORD, bearer, expectError, loginNewDevice, registerBuyer, registerSeller } from '../../support/api';

// auth-rbac-isolation-C14: ganti password -> sesi lain tidak bisa refresh.
test('C14 ganti password pembeli mencabut sesi lain', async ({ request }) => {
  const b = await registerBuyer(request);
  const other = await loginNewDevice(request, b.phone);
  const auth = { ...b.headers, ...bearer(b.access_token) };
  const newPassword = 'Ganti-Pass-2027!';

  const bad = await request.put(`${API}/me/password`, { headers: auth, data: { current_password: 'Salah-Besar-1!', new_password: newPassword } });
  const body = await expectError(bad, 400, 'VALIDATION_ERROR');
  expect(body.error.details?.[0].field).toBe('current_password');
  const weak = await request.put(`${API}/me/password`, { headers: auth, data: { current_password: TEST_PASSWORD, new_password: 'password' } });
  await expectError(weak, 400, 'VALIDATION_ERROR');

  const res = await request.put(`${API}/me/password`, { headers: auth, data: { current_password: TEST_PASSWORD, new_password: newPassword } });
  expect(res.status(), await res.text()).toBe(204);

  expect((await request.get(`${API}/me`, { headers: auth })).status()).toBe(200); // sesi ini tetap
  const otherRefresh = await request.post(`${API}/auth/buyer/refresh`, { headers: other.headers, data: { refresh_token: other.refresh_token } });
  expect(otherRefresh.status()).toBe(401);
  expect((await request.get(`${API}/me`, { headers: { ...other.headers, ...bearer(other.access_token) } })).status()).toBe(401);

  const old = await request.post(`${API}/auth/buyer/login`, { headers: b.headers, data: { phone: b.phone, password: TEST_PASSWORD } });
  expect(old.status()).toBe(401);
  const fresh = await request.post(`${API}/auth/buyer/login`, { headers: b.headers, data: { phone: b.phone, password: newPassword } });
  expect(fresh.status()).toBe(200);
});

test('C14 ganti password penjual mencabut sesi lain', async ({ request }) => {
  const s = await registerSeller(request);
  const other = await loginNewDevice(request, s.phone, TEST_PASSWORD, 'com.daridanke.seller', 'seller');
  const auth = { ...s.headers, ...bearer(s.access_token) };
  const res = await request.put(`${API}/me/password`, { headers: auth, data: { current_password: TEST_PASSWORD, new_password: 'Ganti-Pass-2027!' } });
  expect(res.status(), await res.text()).toBe(204);
  expect((await request.get(`${API}/me`, { headers: auth })).status()).toBe(200);
  const refresh = await request.post(`${API}/auth/seller/refresh`, { headers: other.headers, data: { refresh_token: other.refresh_token } });
  expect(refresh.status()).toBe(401);
});
