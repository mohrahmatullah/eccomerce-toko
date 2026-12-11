import { test, expect } from '../../support/auth';
import { API, sql } from '../../support/api';
import { auth } from '../../support/stores';
import { makeAdmin, registerBuyer, seedOrder } from '../../support/api';
import { centre, here } from '../../support/discovery';
import {
  delivered, deliveredIn, exportReady, review, reviewCount, reviewed, runNow, storeRating,
} from '../../fixtures/privacy';
import { buyerHeaders, place, world } from '../../fixtures/orders';

// Skenario yang tidak mengubah setting global (yang mengubahnya ada di global.spec.ts).
const code = async (r: { json(): Promise<any> }) => (await r.json()).error?.code as string;

// buyer-profile-reviews-privacy-N06
test('N06 nama 1 karakter ditolak dan nama tidak berubah', async ({ request, buyer }) => {
  const r = await request.put(`${API}/buyer/profile`, { headers: buyer.auth, data: { full_name: 'B' } });
  expect(r.status()).toBe(400);
  expect(await code(r)).toBe('VALIDATION_ERROR');
  const g = await request.get(`${API}/buyer/profile`, { headers: buyer.auth });
  expect((await g.json()).data.full_name).toBe('Pembeli Uji');
  const ok = await request.put(`${API}/buyer/profile`, { headers: buyer.auth, data: { full_name: ' Budi Santoso ' } });
  expect(ok.status()).toBe(200);
  expect((await (await request.get(`${API}/buyer/profile`, { headers: buyer.auth })).json()).data.full_name).toBe('Budi Santoso');
});

// buyer-profile-reviews-privacy-N01
test('N01 rating 0 atau komentar 501 karakter ditolak', async ({ request }) => {
  const d = await delivered(request);
  for (const data of [{ rating: 0 }, { rating: 6 }, { rating: 3, comment: 'x'.repeat(501) }]) {
    const r = await review(request, d.p, data);
    expect(r.status(), JSON.stringify(data)).toBe(400);
    expect(await code(r)).toBe('VALIDATION_ERROR');
  }
  expect(reviewCount(d.p.id)).toBe(0);
});

// buyer-profile-reviews-privacy-N02
test('N02 order belum selesai tidak dapat diulas', async ({ request }) => {
  const w = await world(request);
  const p = await place(request, w);
  const r = await review(request, p, { rating: 5 });
  expect(r.status()).toBe(409);
  const e = (await r.json()).error;
  expect(e.code).toBe('INVALID_STATE_TRANSITION');
  expect(e.message).toBe('Pesanan belum dapat diulas.');
  expect(reviewCount(p.id)).toBe(0);
});

// buyer-profile-reviews-privacy-C03 sisi API, N03
test('N03 ulasan kedua ditolak, hanya satu tersimpan dan rating dihitung', async ({ request }) => {
  const d = await delivered(request);
  await reviewed(request, d, 4);
  expect(storeRating(d.w.store)).toEqual({ avg: '4.00', count: 1 });
  const again = await review(request, d.p, { rating: 1 });
  expect(again.status()).toBe(409);
  expect(await code(again)).toBe('ALREADY_EXISTS');
  expect(reviewCount(d.p.id)).toBe(1);
  expect(storeRating(d.w.store)).toEqual({ avg: '4.00', count: 1 });
});

// buyer-profile-reviews-privacy-N04
test('N04 order pembeli lain: 404', async ({ request, buyer }) => {
  const d = await delivered(request);
  const r = await request.post(`${API}/buyer/orders/${d.p.id}/review`, { headers: buyer.auth, data: { rating: 5 } });
  expect(r.status()).toBe(404);
  expect(await code(r)).toBe('NOT_FOUND');
  expect(reviewCount(d.p.id)).toBe(0);
});

// buyer-profile-reviews-privacy-E01
test('E01 komentar HTML dan karakter kontrol disanitasi', async ({ request }) => {
  const d = await delivered(request);
  const r = await review(request, d.p, { rating: 5, comment: '<b>Enak</b><script>x()</script>\u0007 sekali' });
  expect(r.status(), await r.text()).toBe(201);
  const stored = sql(`SELECT comment FROM reviews WHERE order_id='${d.p.id}'`);
  expect(stored).not.toMatch(/[<>\u0000-\u0008]/);
  expect(stored).toContain('Enak');
  const list = await request.get(`${API}/buyer/stores/${d.w.store}/reviews`, { headers: buyerHeaders(d.p) });
  expect(JSON.stringify((await list.json()).data)).not.toContain('<');
});

// buyer-profile-reviews-privacy-M01
test('M01 token penjual tidak dapat mengulas', async ({ request }) => {
  const d = await delivered(request);
  const r = await request.post(`${API}/buyer/orders/${d.p.id}/review`, { headers: auth(d.w.seller), data: { rating: 5 } });
  expect(r.status()).toBe(403);
  expect(await code(r)).toBe('FORBIDDEN_ROLE');
  expect(reviewCount(d.p.id)).toBe(0);
});

// buyer-profile-reviews-privacy-E02, E03 (moderasi lewat API admin)
test('E02/E03 ulasan tersembunyi hilang dari daftar; ulasan terakhir menjadikan rating null', async ({ request }) => {
  const d1 = await delivered(request);
  const d2 = await deliveredIn(request, d1.w);
  const id1 = await reviewed(request, d1, 5, 'Mantap');
  const id2 = await reviewed(request, d2, 3, 'Biasa');
  expect(storeRating(d1.w.store)).toEqual({ avg: '4.00', count: 2 });
  const ops = await makeAdmin(request, 'OPS_ADMIN');
  const hide = (id: string) => request.post(`${API}/admin/reviews/${id}/hide`, { headers: ops.session, data: { reason: 'Kata kasar' } });
  expect((await hide(id1)).status()).toBe(200);
  expect(storeRating(d1.w.store)).toEqual({ avg: '3.00', count: 1 });
  const list = await request.get(`${API}/buyer/stores/${d1.w.store}/reviews`, { headers: buyerHeaders(d1.p) });
  const ids = (await list.json()).data.map((x: { id: string }) => x.id);
  expect(ids).toEqual([id2]);
  expect((await hide(id2)).status()).toBe(200);
  expect(storeRating(d1.w.store)).toEqual({ avg: '', count: 0 });
  // audit tercatat
  expect(Number(sql(`SELECT count(*) FROM admin_audit_logs WHERE action='REVIEW_HIDE' AND target_id='${id1}'`))).toBe(1);
});

// buyer-profile-reviews-privacy-C05
test('C05 ekspor berisi data pembeli itu saja', async ({ request }) => {
  const d = await delivered(request);
  const other = await delivered(request);
  await reviewed(request, d, 5, 'Bagus');
  const { body } = await exportReady(request, buyerHeaders(d.p));
  expect(body.profile.id).toBe(d.p.buyer.user.id);
  expect(body.orders.map((o: { id: string }) => o.id)).toEqual([d.p.id]);
  expect(body.reviews).toHaveLength(1);
  const text = JSON.stringify(body);
  expect(text).not.toContain(other.p.id);
  expect(text).not.toContain(other.p.buyer.user.id);
  expect(text).not.toMatch(/"pin"/i);
});

// buyer-profile-reviews-privacy-N05, M03, M05
test('N05/M03/M05 cooldown, IDOR, dan berkas kedaluwarsa', async ({ request, buyer }) => {
  const mine = buyer.auth;
  const first = await request.post(`${API}/me/export`, { headers: mine });
  expect(first.status()).toBe(202);
  const id = (await first.json()).data.id;
  const second = await request.post(`${API}/me/export`, { headers: mine });
  expect(second.status()).toBe(429);
  expect(await code(second)).toBe('RATE_LIMITED');
  expect(Number(sql(`SELECT count(*) FROM user_exports WHERE user_id='${buyer.user.id}'`))).toBe(1);

  const stranger = await registerBuyer(request);
  const idor = await request.get(`${API}/me/export/${id}`, { headers: { ...stranger.headers, Authorization: `Bearer ${stranger.access_token}` } });
  expect(idor.status()).toBe(404);
  expect(await code(idor)).toBe('NOT_FOUND');

  // tunggu READY lalu kedaluwarsakan
  const deadline = Date.now() + 30_000;
  for (;;) {
    const s = sql(`SELECT status FROM user_exports WHERE id='${id}'`);
    if (s === 'READY') break;
    if (Date.now() > deadline) throw new Error(`ekspor tidak READY: ${s}`);
    await new Promise((r) => setTimeout(r, 400));
  }
  sql(`UPDATE user_exports SET expires_at = now() - interval '1 minute' WHERE id='${id}'`);
  const gone = await request.get(`${API}/me/export/${id}`, { headers: mine });
  expect(gone.status()).toBe(410);
  const e = (await gone.json()).error;
  expect(e.code).toBe('EXPORT_EXPIRED');
  expect(JSON.stringify(e)).not.toContain('download_url');
});

// buyer-profile-reviews-privacy-E06
test('E06 pembeli baru: profil dan array kosong', async ({ request, buyer }) => {
  const { body } = await exportReady(request, buyer.auth);
  expect(body.profile.id).toBe(buyer.user.id);
  for (const k of ['orders', 'addresses', 'disputes', 'reviews']) expect(body[k], k).toEqual([]);
});

// buyer-profile-reviews-privacy-C10, E05
test('C10/E05 anonimisasi akun terhapus, total order tetap, job idempoten', async ({ request }) => {
  const b = await registerBuyer(request);
  const { orderId } = seedOrder(b.user.id, 'COMPLETED');
  const total = sql(`SELECT total_amount FROM orders WHERE id='${orderId}'`);
  const del = await request.delete(`${API}/me`, { headers: { ...b.headers, Authorization: `Bearer ${b.access_token}` } });
  expect(del.status(), await del.text()).toBe(204);
  const key = `ANONYMISE_USER:${b.user.id}`;
  expect(await runNow(key)).toBe('DONE');
  const snap = () => sql(`SELECT u.status, u.full_name, u.phone_e164, o.recipient_name, o.recipient_phone, o.address_text, o.total_amount FROM users u JOIN orders o ON o.buyer_id=u.id WHERE u.id='${b.user.id}'`);
  const first = snap();
  expect(first).toContain('DELETED');
  expect(first).not.toContain('Pembeli Uji');
  expect(first).not.toContain('Budi');
  expect(first).not.toContain('Jl. Mawar 5');
  expect(first.endsWith(`|${total}`)).toBe(true);
  sql(`UPDATE jobs SET status='PENDING' WHERE dedupe_key='${key}'`);
  expect(await runNow(key)).toBe('DONE');
  expect(snap()).toBe(first);
});

// buyer-profile-reviews-privacy-E08
test('E08 discovery normal tidak menyimpan lokasi baru milik pembeli', async ({ request, buyer }) => {
  const c = centre();
  const count = () =>
    sql(
      `SELECT (SELECT count(*) FROM gps_integrity_events WHERE user_id='${buyer.user.id}'), ` +
        `(SELECT count(*) FROM orders WHERE buyer_id='${buyer.user.id}'), ` +
        `(SELECT count(*) FROM buyer_addresses WHERE user_id='${buyer.user.id}')`,
    );
  const before = count();
  for (const p of ['stores', 'products']) {
    const r = await request.get(`${API}/buyer/discover/${p}?${here(c)}&radius_m=1000`, { headers: buyer.auth });
    expect(r.status(), await r.text()).toBe(200);
  }
  expect(count()).toBe(before);
  expect(before).toBe('0|0|0');
});
