import { test, expect } from '@playwright/test';
import { API, bearer, makeAdmin, registerBuyer, registerSeller } from '../../support/api';

// auth-rbac-isolation-C12: GET /me untuk pembeli, penjual, dan admin -> profil role masing-masing.
test('C12 GET /me mengembalikan profil role-nya sendiri', async ({ request }) => {
  const b = await registerBuyer(request);
  const s = await registerSeller(request);
  const a = await makeAdmin(request, 'SUPPORT_VIEWER');

  const rb = await request.get(`${API}/me`, { headers: { ...b.headers, ...bearer(b.access_token) } });
  expect(rb.status()).toBe(200);
  const db = (await rb.json()).data;
  expect(db).toMatchObject({ id: b.user.id, role: 'BUYER' });

  const rs = await request.get(`${API}/me`, { headers: { ...s.headers, ...bearer(s.access_token) } });
  expect(rs.status()).toBe(200);
  expect((await rs.json()).data).toMatchObject({ id: s.user.id, role: 'SELLER' });

  const ra = await request.get(`${API}/me`, { headers: a.session });
  expect(ra.status()).toBe(200);
  expect((await ra.json()).data).toMatchObject({ id: a.id, role: 'ADMIN' });
});
