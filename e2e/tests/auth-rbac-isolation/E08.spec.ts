import { test, expect } from '@playwright/test';
import { API, bearer, expectError, registerBuyer, sql } from '../../support/api';

// auth-rbac-isolation-E08: logout lalu access token lama -> UNAUTHENTICATED; refresh family dicabut.
test('E08 logout mencabut access dan refresh', async ({ request }) => {
  const b = await registerBuyer(request);
  const me = () => request.get(`${API}/me`, { headers: { ...b.headers, ...bearer(b.access_token) } });
  const before = await me();
  expect(before.status(), await before.text()).toBe(200);
  expect((await before.json()).data).toMatchObject({ id: b.user.id, role: 'BUYER', phone_e164: b.user.phone_e164 });

  const out = await request.post(`${API}/auth/buyer/logout`, { headers: { ...b.headers, ...bearer(b.access_token) } });
  expect(out.status(), await out.text()).toBe(204);

  await expectError(await me(), 401, 'UNAUTHENTICATED');
  const refresh = await request.post(`${API}/auth/buyer/refresh`, { headers: b.headers, data: { refresh_token: b.refresh_token } });
  await expectError(refresh, 401, 'UNAUTHENTICATED');
  expect(sql(`SELECT count(*) FROM refresh_tokens WHERE user_id='${b.user.id}' AND revoked_at IS NULL`)).toBe('0');
});

test('E08 tanpa token / token rusak / X-App-Id tidak cocok -> UNAUTHENTICATED', async ({ request }) => {
  const b = await registerBuyer(request);
  await expectError(await request.get(`${API}/me`, { headers: b.headers }), 401, 'UNAUTHENTICATED');
  await expectError(await request.get(`${API}/me`, { headers: { ...b.headers, ...bearer('abc.def.ghi') } }), 401, 'UNAUTHENTICATED');
  const wrongApp = { ...b.headers, 'X-App-Id': 'com.daridanke.seller', ...bearer(b.access_token) };
  await expectError(await request.get(`${API}/me`, { headers: wrongApp }), 401, 'UNAUTHENTICATED');
});
