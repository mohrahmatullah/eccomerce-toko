import { test, expect } from '@playwright/test';
import { API, bearer, expectError, registerBuyer, sql } from '../../support/api';

// auth-rbac-isolation-M02: X-App-Id dipalsukan pada token sah -> 401 UNAUTHENTICATED, state tidak berubah.
test('M02 token buyer dengan X-App-Id seller ditolak dan tidak ada efek', async ({ request }) => {
  const b = await registerBuyer(request);
  const forged = { ...b.headers, 'X-App-Id': 'com.daridanke.seller', ...bearer(b.access_token) };
  await expectError(await request.get(`${API}/me`, { headers: forged }), 401, 'UNAUTHENTICATED');
  await expectError(await request.get(`${API}/seller/orders`, { headers: forged }), 401, 'UNAUTHENTICATED');
  await expectError(await request.get(`${API}/buyer/cart`, { headers: forged }), 401, 'UNAUTHENTICATED');
  const out = await request.delete(`${API}/me`, { headers: forged });
  await expectError(out, 401, 'UNAUTHENTICATED');
  expect(sql(`SELECT status FROM users WHERE id='${b.user.id}'`)).toBe('ACTIVE');
  expect(sql(`SELECT count(*) FROM refresh_tokens WHERE user_id='${b.user.id}' AND revoked_at IS NULL`)).toBe('1');
  // header yang benar tetap bekerja
  expect((await request.get(`${API}/me`, { headers: { ...b.headers, ...bearer(b.access_token) } })).status()).toBe(200);
});

test('M02 tanpa X-App-Id dengan token sah -> 401', async ({ request }) => {
  const b = await registerBuyer(request);
  const { 'X-App-Id': _a, ...noApp } = b.headers;
  await expectError(await request.get(`${API}/me`, { headers: { ...noApp, ...bearer(b.access_token) } }), 401, 'UNAUTHENTICATED');
});
