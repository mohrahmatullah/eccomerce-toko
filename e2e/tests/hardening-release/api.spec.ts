import { test, expect, request as pwRequest, type APIRequestContext, type APIResponse } from '@playwright/test';
import fs from 'node:fs';
import path from 'node:path';
import { randomUUID } from 'node:crypto';
import { API, bearer, clientHeaders, expectError, jwtClaims, makeAdmin, registerBuyer, registerSeller, seedOrder, sql } from '../../support/api';
import { forgeJwt } from '../../support/jwt';
import { ready } from '../../support/checkout';
import { shop, order as placeOrder } from '../../support/checkout';
import { act, advance, buyerAct, buyerHeaders, pinOf, place, sellerFix, status, stock, world } from '../../fixtures/orders';

// hardening-release: penerimaan lintas modul (DOD-01, DOD-03..05, DOD-08). Perbedaan kode dari spesifikasi (A88-A90 di
// openspec/frd-review.md) diuji sebagaimana perilaku yang dikirim: penolakannya sama (tanpa efek), kodenya yang berbeda.

const ZERO = '00000000-0000-4000-8000-000000000000';
// Penolakan lintas peran yang dikirim: 403 FORBIDDEN_ROLE atau AUDIENCE_MISMATCH (spesifikasi: AUDIENCE_MISMATCH saja; A88).
const REFUSED = ['FORBIDDEN_ROLE', 'AUDIENCE_MISMATCH'];
const REFUSED_ADMIN = [...REFUSED, 'UNAUTHENTICATED'];
const data = async (r: APIResponse) => (await r.json()).data;

// hardening-release-C03
test('C03 /openapi.json valid dan memuat setiap rute FRD §6.3-6.9', async ({ request }) => {
  const res = await request.get('/openapi.json');
  expect(res.status()).toBe(200);
  const doc = await res.json();
  expect(doc.openapi).toMatch(/^3\./);
  expect(doc.info?.title).toBeTruthy();
  const paths: Record<string, Record<string, { responses?: object }>> = doc.paths;
  expect(Object.keys(paths).length).toBeGreaterThan(100);
  for (const [p, ops] of Object.entries(paths)) {
    for (const [m, op] of Object.entries(ops)) expect(op.responses, `${m} ${p} tanpa responses`).toBeTruthy();
  }
  const norm = (p: string) => p.replace(/\{[^}]+\}/g, '{}');
  const have = new Map<string, Set<string>>();
  for (const [p, ops] of Object.entries(paths)) have.set(norm(p), new Set(Object.keys(ops).map((m) => m.toUpperCase())));
  // Selisih sadar dengan FRD (A88): web-push didaftarkan lewat POST, bukan PUT.
  const deviations: Record<string, string> = { 'PUT /seller/web-push/subscribe': 'POST' };
  const routes: Array<{ section: string; methods: string[]; path: string }> = JSON.parse(
    fs.readFileSync(path.join(__dirname, '..', '..', 'fixtures', 'frd-routes.json'), 'utf8'),
  );
  expect(routes.length).toBeGreaterThan(100);
  const missing: string[] = [];
  for (const r of routes) {
    const got = have.get(norm(`${API}${r.path}`)) ?? have.get(norm(r.path));
    const wanted = r.methods.map((m) => deviations[`${m} ${r.path}`] ?? m);
    if (!got || !wanted.some((m) => got.has(m))) missing.push(`${r.methods.join('/')} ${r.path}`);
  }
  expect(missing, `rute FRD yang hilang dari OpenAPI`).toEqual([]);
});

// hardening-release-C04: matriks audiens x seluruh operasi /buyer, /seller, /admin dari OpenAPI.
test('C04 matriks role x endpoint: kredensial salah ditolak tanpa mengubah data', async ({ request: shared }) => {
  test.setTimeout(180_000);
  const base = process.env.E2E_API_URL ?? 'http://127.0.0.1:8080';
  // Konteks terpisah: login admin menaruh cookie sesi di jar konteks yang dipakainya dan itu membuat panggilan "anon" lolos.
  const adminCtx = await pwRequest.newContext({ baseURL: base });
  const request = await pwRequest.newContext({ baseURL: base });
  const doc0 = await (await shared.get('/openapi.json')).json();
  const doc = doc0;
  const b = await registerBuyer(request);
  const s = await registerSeller(request);
  const bAuth = { ...b.headers, ...bearer(b.access_token) };
  const sAuth = { ...s.headers, ...bearer(s.access_token) };
  const admin = await makeAdmin(adminCtx, 'SUPER_ADMIN');
  const cookieOnly = (app: 'com.daridanke.buyer' | 'com.daridanke.seller') => ({ ...admin.session, 'X-App-Id': app });
  const anon = (app: 'com.daridanke.buyer' | 'com.daridanke.seller' | 'web-admin') => clientHeaders({ app });
  const skip = (m: string, p: string) => m === 'delete' && /\/me$/.test(p);
  const before = { buyerStatus: sql(`SELECT status FROM users WHERE id='${b.user.id}'`), sellerStatus: sql(`SELECT status FROM users WHERE id='${s.user.id}'`) };

  const fails: string[] = [];
  let cells = 0;
  const call = async (m: string, url: string, headers: Record<string, string>) =>
    request.fetch(url, { method: m.toUpperCase(), headers: { ...headers, 'X-Forwarded-For': clientHeaders()['X-Forwarded-For'] }, data: ['post', 'put', 'patch'].includes(m) ? {} : undefined });
  const expectCell = async (label: string, m: string, url: string, headers: Record<string, string>, statuses: number[], codes?: string[]) => {
    cells++;
    const r = await call(m, url, headers);
    const body = await r.json().catch(() => ({}));
    if (!statuses.includes(r.status()) || (codes && !codes.includes(body?.error?.code))) fails.push(`${label} ${m.toUpperCase()} ${url}: ${r.status()} ${body?.error?.code}`);
  };
  for (const [p, ops] of Object.entries<Record<string, unknown>>(doc.paths)) {
    const url = p.replace(/\{[^}]+\}/g, ZERO);
    for (const m of Object.keys(ops)) {
      if (skip(m, p)) continue;
      if (p.startsWith(`${API}/buyer/`)) {
        await expectCell('anon', m, url, anon('com.daridanke.buyer'), [401]);
        await expectCell('seller->buyer', m, url, { ...sAuth, 'X-App-Id': 'com.daridanke.seller' }, [403], REFUSED);
        await expectCell('admin cookie->buyer', m, url, cookieOnly('com.daridanke.buyer'), [401]);
      } else if (p.startsWith(`${API}/seller/`)) {
        await expectCell('anon', m, url, anon('com.daridanke.seller'), [401]);
        await expectCell('buyer->seller', m, url, bAuth, [403], REFUSED);
        await expectCell('admin cookie->seller', m, url, cookieOnly('com.daridanke.seller'), [401]);
      } else if (p.startsWith(`${API}/admin/`)) {
        await expectCell('anon', m, url, anon('web-admin'), [401]);
        // Rute admin hanya mengenal cookie sesi: token Bearer aplikasi bukan kredensial admin (A88).
        await expectCell('buyer->admin', m, url, bAuth, [401, 403], REFUSED_ADMIN);
        await expectCell('seller->admin', m, url, sAuth, [401, 403], REFUSED_ADMIN);
      }
    }
  }
  expect(cells).toBeGreaterThan(300);
  expect(fails, `sel matriks yang menyimpang (${fails.length}/${cells})`).toEqual([]);
  expect(sql(`SELECT status FROM users WHERE id='${b.user.id}'`)).toBe(before.buyerStatus);
  expect(sql(`SELECT status FROM users WHERE id='${s.user.id}'`)).toBe(before.sellerStatus);
  await request.dispose();
  await adminCtx.dispose();
});

// hardening-release-N03
test('N03 token silang: pembeli di /seller/* dan penjual di /buyer/* ditolak 403 tanpa mengubah data', async ({ request }) => {
  const b = await registerBuyer(request);
  const s = await registerSeller(request);
  const bAuth = { ...b.headers, ...bearer(b.access_token) };
  const sAuth = { ...s.headers, ...bearer(s.access_token) };
    const refused = async (res: APIResponse) => {
    expect(res.status(), await res.text()).toBe(403);
    expect(REFUSED).toContain((await res.json()).error.code);
  };
  await refused(await request.get(`${API}/seller/orders`, { headers: bAuth }));
  await refused(await request.get(`${API}/buyer/orders`, { headers: sAuth }));
  await refused(await request.put(`${API}/buyer/cart/items/${ZERO}`, { headers: sAuth, data: { qty: 1 } }));
  expect(sql(`SELECT count(*) FROM carts WHERE buyer_id='${b.user.id}'`)).toBe('0');
});

// hardening-release-M01
test('M01 sesi admin (cookie) di /buyer/* tidak diakui sebagai kredensial', async ({ request }) => {
  const a = await makeAdmin(request, 'SUPER_ADMIN');
  const ctx = await pwRequest.newContext({ baseURL: process.env.E2E_API_URL ?? 'http://127.0.0.1:8080' });
  // A89: spesifikasi menulis 403 AUDIENCE_MISMATCH; cookie admin bukan kredensial buyer sama sekali, jadi 401 UNAUTHENTICATED.
  await expectError(await ctx.get(`${API}/buyer/orders`, { headers: { ...a.session, 'X-App-Id': 'com.daridanke.buyer' } }), 401, 'UNAUTHENTICATED');
  await expectError(await ctx.get(`${API}/buyer/cart`, { headers: { ...a.session, 'X-App-Id': 'com.daridanke.buyer' } }), 401, 'UNAUTHENTICATED');
  await ctx.dispose();
});

// hardening-release-M02
test('M02 pembeli A membaca order pembeli B: 404 NOT_FOUND', async ({ request }) => {
  const a = await registerBuyer(request);
  const other = await registerBuyer(request);
  const { orderId } = seedOrder(other.user.id);
  await expectError(await request.get(`${API}/buyer/orders/${orderId}`, { headers: { ...a.headers, ...bearer(a.access_token) } }), 404, 'NOT_FOUND', 'Data tidak ditemukan.');
  expect((await request.get(`${API}/buyer/orders/${orderId}`, { headers: { ...other.headers, ...bearer(other.access_token) } })).status()).toBe(200);
});

// hardening-release-M03
test('M03 token penjual dengan X-App-Id pembeli dipalsukan ditolak 401', async ({ request }) => {
  const s = await registerSeller(request);
  const forged = { ...s.headers, 'X-App-Id': 'com.daridanke.buyer', ...bearer(s.access_token) };
  // A90: spesifikasi menulis AUDIENCE_MISMATCH; pasangan token/X-App-Id yang salah menghasilkan UNAUTHENTICATED (tak ada efek).
  await expectError(await request.get(`${API}/buyer/orders`, { headers: forged }), 401, 'UNAUTHENTICATED');
  await expectError(await request.get(`${API}/me`, { headers: forged }), 401, 'UNAUTHENTICATED');
});

// hardening-release-M04
test('M04 refresh token penjual di /auth/buyer/refresh ditolak dan family tidak berubah', async ({ request }) => {
  const s = await registerSeller(request);
  const live = () => sql(`SELECT count(*) FROM refresh_tokens WHERE user_id='${s.user.id}' AND revoked_at IS NULL AND used_at IS NULL`);
  expect(live()).toBe('1');
  const res = await request.post(`${API}/auth/buyer/refresh`, { headers: clientHeaders({ app: 'com.daridanke.buyer' }), data: { refresh_token: s.refresh_token } });
  expect([401, 403]).toContain(res.status());
  expect(live()).toBe('1');
  // refresh yang sama masih sah di grup penjual
  const ok = await request.post(`${API}/auth/seller/refresh`, { headers: s.headers, data: { refresh_token: s.refresh_token } });
  expect(ok.status(), await ok.text()).toBe(200);
});

// hardening-release-M05
test('M05 JWT bertanda tangan sah dengan aud=buyer dan role=SELLER ditolak 403', async ({ request }) => {
  const b = await registerBuyer(request);
  const real = jwtClaims(b.access_token);
  const forged = forgeJwt({ sub: String(real.sub), did: String(real.did) }, { role: 'SELLER' });
  const h = { ...b.headers, ...bearer(forged) };
  const res = await request.get(`${API}/buyer/orders`, { headers: h });
  expect(res.status(), await res.text()).toBe(403);
  expect(REFUSED).toContain((await res.json()).error.code);
  // kontrol: klaim yang konsisten diterima (kunci rakitan memang sah)
  const consistent = forgeJwt({ sub: String(real.sub), did: String(real.did) });
  expect((await request.get(`${API}/buyer/orders`, { headers: { ...b.headers, ...bearer(consistent) } })).status()).toBe(200);
  // dan klaim aud=seller dengan role=BUYER ditolak di rute pembeli
  const swapped = forgeJwt({ sub: String(real.sub), did: String(real.did) }, { aud: 'daridanke-seller', app_pkg: 'com.daridanke.seller' });
  const sw = await request.get(`${API}/buyer/orders`, { headers: { ...b.headers, 'X-App-Id': 'com.daridanke.seller', ...bearer(swapped) } });
  expect(sw.status(), await sw.text()).toBe(403);
  expect(REFUSED).toContain((await sw.json()).error.code);
});

// hardening-release-N07
test('N07 20 PIN salah paralel: paling banyak 5 terhitung, sisanya 423 PIN_LOCKED, attempts <= 5', async ({ request }) => {
  const w = await world(request);
  const p = await place(request, w, 1);
  await advance(request, w, p, 'OUT_FOR_DELIVERY');
  const { pin } = await pinOf(request, p);
  const bad = pin === '000000' ? '111111' : '000000';
  const rs = await Promise.all(
    Array.from({ length: 20 }, () => act(request, w, p.id, 'deliver', { pin: bad, gps: sellerFix(w.d, 60) })),
  );
  const codes = await Promise.all(rs.map(async (r) => `${r.status()} ${(await r.json()).error?.code}`));
  const counted = codes.filter((c) => c === '422 PIN_INVALID').length;
  const locked = codes.filter((c) => c === '423 PIN_LOCKED').length;
  expect(counted, codes.join(', ')).toBeLessThanOrEqual(5);
  expect(counted + locked, codes.join(', ')).toBe(20);
  expect(Number(sql(`SELECT attempts FROM order_handovers WHERE order_id='${p.id}'`))).toBeLessThanOrEqual(5);
  await expectError(await act(request, w, p.id, 'deliver', { pin, gps: sellerFix(w.d, 60) }), 423, 'PIN_LOCKED', 'Terlalu banyak percobaan. Coba lagi 30 menit.');
  expect(status(p.id)).toBe('OUT_FOR_DELIVERY');
});

// hardening-release-N08
test('N08 order COMPLETED tidak dapat dikembalikan: 409 INVALID_STATE_TRANSITION dan trigger DB menolak', async ({ request }) => {
  const w = await world(request);
  const p = await place(request, w, 1);
  await advance(request, w, p, 'OUT_FOR_DELIVERY');
  const { pin } = await pinOf(request, p);
  expect((await act(request, w, p.id, 'deliver', { pin, gps: sellerFix(w.d, 60) })).status()).toBe(200);
  const done = await buyerAct(request, p, 'confirm-received');
  expect(done.status(), await done.text()).toBe(200);
  expect(status(p.id)).toBe('COMPLETED');
  const v = Number(sql(`SELECT version FROM orders WHERE id='${p.id}'`));
  await expectError(await act(request, w, p.id, 'accept', { version: v }), 409, 'INVALID_STATE_TRANSITION');
  await expectError(await buyerAct(request, p, 'cancel', { reason_code: 'CHANGED_MIND' }), 409, 'INVALID_STATE_TRANSITION');
  expect(() => sql(`UPDATE orders SET status='PENDING_SELLER' WHERE id='${p.id}'`)).toThrow(/INVALID_STATE_TRANSITION|P0001/);
  expect(status(p.id)).toBe('COMPLETED');
});

// hardening-release-E01
test('E01 dua accept serentak: satu 200, satu 409 VERSION_CONFLICT, stok dikurangi sekali', async ({ request }) => {
  const w = await world(request, { stock: 10 });
  const p = await place(request, w, 2);
  const [r1, r2] = await Promise.all([act(request, w, p.id, 'accept', { version: 1 }), act(request, w, p.id, 'accept', { version: 1 })]);
  expect([r1.status(), r2.status()].sort()).toEqual([200, 409]);
  const lost = r1.status() === 409 ? r1 : r2;
  expect((await lost.json()).error.code).toBe('VERSION_CONFLICT');
  expect(stock(w.tomat)).toBe(8);
  expect(Number(sql(`SELECT count(*) FROM order_status_history WHERE order_id='${p.id}' AND to_status='ACCEPTED'`))).toBe(1);
});

// hardening-release-E02
test('E02 10 checkout serentak berkunci sama: satu order, sisanya replay', async ({ request }) => {
  const { b, quoteId } = await ready(request, shop());
  const key = randomUUID();
  const rs = await Promise.all(Array.from({ length: 10 }, () => placeOrder(request, b, quoteId, key)));
  const statuses = rs.map((r) => r.status()).sort();
  expect(statuses.filter((s) => s === 201).length).toBe(1);
  expect(statuses.every((s) => s === 200 || s === 201), statuses.join(',')).toBe(true);
  const ids = new Set(await Promise.all(rs.map(async (r) => (await data(r)).order_id)));
  expect(ids.size).toBe(1);
  expect(sql(`SELECT count(*) FROM orders WHERE buyer_id='${b.user.id}'`)).toBe('1');
});
