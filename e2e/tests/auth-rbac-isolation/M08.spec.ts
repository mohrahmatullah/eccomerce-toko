import { test, expect, request as pw } from '@playwright/test';
import { API, bearer, makeAdmin, registerBuyer, registerSeller, sql } from '../../support/api';

// auth-rbac-isolation-M08: setiap pasangan role x rute terproteksi sesuai matriks FRD §2.2.
// Sel: [status, kode error | null]. Rute stub yang diizinkan menjawab 404 NOT_FOUND (belum ada fiturnya).
type Cell = [number, string | null];
const KEY = 'otp_ttl_sec';

test('M08 matriks role x rute (buyer, seller, 4 sub-peran admin)', async ({ request, baseURL }) => {
  const buyer = await registerBuyer(request);
  const seller = await registerSeller(request);
  const admins = {
    SUPER_ADMIN: await makeAdmin(request, 'SUPER_ADMIN'),
    OPS_ADMIN: await makeAdmin(request, 'OPS_ADMIN'),
    DISPUTE_MEDIATOR: await makeAdmin(request, 'DISPUTE_MEDIATOR'),
    SUPPORT_VIEWER: await makeAdmin(request, 'SUPPORT_VIEWER'),
  };
  const before = sql(`SELECT value FROM system_settings WHERE key='${KEY}'`);

  const actors: Record<string, Record<string, string>> = {
    BUYER: { ...buyer.headers, ...bearer(buyer.access_token) },
    SELLER: { ...seller.headers, ...bearer(seller.access_token) },
    ...Object.fromEntries(Object.entries(admins).map(([k, v]) => [k, v.session])),
  };
  const adminRoles = Object.keys(admins);
  const forbidden: Cell = [403, 'FORBIDDEN_ROLE'];
  const audience: Cell = [403, 'AUDIENCE_MISMATCH'];
  const unauth: Cell = [401, 'UNAUTHENTICATED'];
  const notFound: Cell = [404, 'NOT_FOUND'];

  // [metode, path, body?, harapan per aktor]
  const routes: Array<[string, string, unknown, Record<string, Cell>]> = [
    ['GET', '/me', undefined, Object.fromEntries(Object.keys(actors).map((k) => [k, [200, null] as Cell]))],
    ['GET', '/buyer/wishlist', undefined, { BUYER: notFound, SELLER: audience, ...Object.fromEntries(adminRoles.map((r) => [r, unauth])) }],
    ['GET', '/seller/orders', undefined, { BUYER: forbidden, SELLER: [200, null], ...Object.fromEntries(adminRoles.map((r) => [r, unauth])) }],
    ['GET', '/admin/dashboard/summary', undefined, { BUYER: audience, SELLER: audience, ...Object.fromEntries(adminRoles.map((r) => [r, [200, null] as Cell])) }],
    // pengaturan global: SUPER saja (SETTINGS_WRITE)
    ['PUT', `/admin/settings/${KEY}`, { value: Number(before) }, {
      BUYER: audience, SELLER: audience, SUPER_ADMIN: [200, null],
      OPS_ADMIN: forbidden, DISPUTE_MEDIATOR: forbidden, SUPPORT_VIEWER: forbidden,
    }],
  ];

  // Konteks segar per panggilan: cookie jar `request` akan mengirim cookie admin ke aktor token.
  const fresh = await pw.newContext({ baseURL });
  for (const [method, path, data, expected] of routes) {
    for (const [actor, want] of Object.entries(expected)) {
      const res = await fresh.fetch(`${API}${path}`, { method, headers: actors[actor], data });
      const body = await res.json().catch(() => ({}));
      expect([res.status(), body?.error?.code ?? null], `${actor} ${method} ${path}`).toEqual(want);
    }
  }
  await fresh.dispose();
  expect(sql(`SELECT value FROM system_settings WHERE key='${KEY}'`)).toBe(before);
});
