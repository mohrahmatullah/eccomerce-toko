import { test, expect, type APIResponse } from '@playwright/test';
import { API, expectError, registerBuyer, sql } from '../../support/api';
import { auth } from '../../support/stores';
import { uploadValid } from '../../support/media';
import { jpeg } from '../../fixtures/media';
import {
  act, advance, backdate, buyerAct, buyerHeaders, pinOf, place, runJob, sellerFix, sellerHeaders, status, stock, strikes, world, product,
} from '../../fixtures/orders';

const data = async (r: APIResponse) => (await r.json()).data;
const ok = async (r: APIResponse) => expect(r.status(), await r.text()).toBe(200);
const attemptsOf = (id: string) => Number(sql(`SELECT attempts FROM order_handovers WHERE order_id='${id}'`));
const near = (w: { d: { lat: number; lng: number } }, m: number, over: Record<string, unknown> = {}) => sellerFix(w.d, m, over);

// order-lifecycle-handover-C01
test('C01 lintasan bahagia: terima, siapkan, chat, dispatch, PIN benar, DELIVERED_PAID', async ({ request }) => {
  const w = await world(request, { stock: 10 });
  const p = await place(request, w, 2);
  const accept = await act(request, w, p.id, 'accept', { version: p.version });
  await ok(accept);
  expect(await data(accept)).toMatchObject({ status: 'ACCEPTED', version: 2 });
  expect(sql(`SELECT count(*) FROM order_status_history WHERE order_id='${p.id}' AND from_status='PENDING_SELLER' AND to_status='ACCEPTED' AND actor='SELLER'`)).toBe('1');
  expect(stock(w.tomat)).toBe(8);
  expect(Number(sql(`SELECT round(extract(epoch FROM dispatch_deadline_at - accepted_at)/60) FROM orders WHERE id='${p.id}'`))).toBe(90);
  expect(sql(`SELECT count(*) FROM jobs WHERE dedupe_key='AUTO_CANCEL_NOT_DISPATCHED:${p.id}'`)).toBe('1');

  await ok(await act(request, w, p.id, 'preparing'));
  expect(sql(`SELECT preparing_at IS NOT NULL FROM orders WHERE id='${p.id}'`)).toBe('t');

  // Chat: pembeli menulis, penjual membaca.
  const msg = await buyerAct(request, p, 'messages', { body: 'Pagar warna biru' });
  expect(msg.status(), await msg.text()).toBe(201);
  const list = await data(await request.get(`${API}/seller/orders/${p.id}/messages`, { headers: sellerHeaders(w) }));
  expect(list.map((m: { body: string }) => m.body)).toContain('Pagar warna biru');

  const dispatch = await act(request, w, p.id, 'dispatch', { gps: sellerFix(w.c, 40, { ageSecs: 110 }) });
  await ok(dispatch);
  expect(Object.keys(await data(dispatch)).filter((k) => /pin|qr/i.test(k))).toEqual([]);
  expect(Number(sql(`SELECT round(extract(epoch FROM h.expires_at - o.dispatched_at)/60) FROM order_handovers h JOIN orders o ON o.id=h.order_id WHERE h.order_id='${p.id}'`))).toBe(180);
  expect(attemptsOf(p.id)).toBe(0);

  const { pin } = await pinOf(request, p);
  expect(pin).toMatch(/^\d{6}$/);
  expect(JSON.stringify(await data(dispatch))).not.toContain(pin);
  const done = await act(request, w, p.id, 'deliver', { pin, gps: near(w, 60) });
  await ok(done);
  expect(status(p.id)).toBe('DELIVERED_PAID');
  expect(Number(sql(`SELECT seller_distance_m FROM order_handovers WHERE order_id='${p.id}'`))).toBeGreaterThan(50);
  expect(Number(sql(`SELECT round(extract(epoch FROM complaint_deadline_at - delivered_at)/3600) FROM orders WHERE id='${p.id}'`))).toBe(24);
});

// order-lifecycle-handover-N01
test('N01 pasangan tak valid: 409 INVALID_STATE_TRANSITION, trigger DB menolak UPDATE langsung', async ({ request }) => {
  const w = await world(request);
  const p = await place(request, w, 1);
  await expectError(await act(request, w, p.id, 'preparing'), 409, 'INVALID_STATE_TRANSITION');
  await expectError(await act(request, w, p.id, 'dispatch', { gps: sellerFix(w.c, 40) }), 409, 'INVALID_STATE_TRANSITION');
  await expectError(await request.get(`${API}/buyer/orders/${p.id}/handover`, { headers: buyerHeaders(p) }), 409, 'INVALID_STATE_TRANSITION');
  expect(status(p.id)).toBe('PENDING_SELLER');
  expect(() => sql(`UPDATE orders SET status='COMPLETED' WHERE id='${p.id}'`)).toThrow(/INVALID|transition|P0001/i);
  expect(status(p.id)).toBe('PENDING_SELLER');
  await advance(request, w, p, 'PREPARING');
  const v = Number(sql(`SELECT version FROM orders WHERE id='${p.id}'`));
  await expectError(await act(request, w, p.id, 'accept', { version: v }), 409, 'INVALID_STATE_TRANSITION');
  await expectError(await request.get(`${API}/buyer/orders/${p.id}/handover`, { headers: buyerHeaders(p) }), 409, 'INVALID_STATE_TRANSITION');
});

// order-lifecycle-handover-N02
test('N02 PIN: format salah tidak menambah percobaan; 5 salah mengunci; PIN benar tetap 423', async ({ request }) => {
  const w = await world(request);
  const p = await place(request, w, 1);
  await advance(request, w, p, 'OUT_FOR_DELIVERY');
  const { pin } = await pinOf(request, p);
  const bad = pin === '000000' ? '111111' : '000000';
  await expectError(await act(request, w, p.id, 'deliver', { pin: '12ab', gps: near(w, 60) }), 400, 'VALIDATION_ERROR', 'PIN harus 6 digit.');
  expect(attemptsOf(p.id)).toBe(0);
  for (const left of ['4', '3', '2', '1']) {
    const e = await expectError(await act(request, w, p.id, 'deliver', { pin: bad, gps: near(w, 60) }), 422, 'PIN_INVALID');
    expect(e.error.details?.[0]?.issue).toBe(left);
  }
  await expectError(await act(request, w, p.id, 'deliver', { pin: bad, gps: near(w, 60) }), 423, 'PIN_LOCKED');
  await expectError(await act(request, w, p.id, 'deliver', { pin, gps: near(w, 60) }), 423, 'PIN_LOCKED');
  expect(sql(`SELECT lockout_flagged_at IS NOT NULL FROM order_handovers WHERE order_id='${p.id}'`)).toBe('t');
  expect(status(p.id)).toBe('OUT_FOR_DELIVERY');
});

// order-lifecycle-handover-N03
test('N03 GPS palsu ditolak saat dispatch; terlalu jauh ditolak saat deliver', async ({ request }) => {
  const w = await world(request);
  const p = await place(request, w, 1);
  await advance(request, w, p, 'PREPARING');
  await expectError(await act(request, w, p.id, 'dispatch', { gps: sellerFix(w.c, 40, { is_mock: true }) }), 403, 'MOCK_LOCATION_DETECTED', 'Matikan aplikasi lokasi palsu.');
  expect(status(p.id)).toBe('PREPARING');
  await ok(await act(request, w, p.id, 'dispatch', { gps: sellerFix(w.c, 40, { ageSecs: 110 }) }));
  const { pin } = await pinOf(request, p);
  const far = await expectError(await act(request, w, p.id, 'deliver', { pin, gps: near(w, 310) }), 422, 'OUT_OF_RANGE');
  expect(far.error.message).toMatch(/terlalu jauh dari titik antar \(\d+ m\)/);
  expect(status(p.id)).toBe('OUT_FOR_DELIVERY');
  expect(attemptsOf(p.id)).toBe(0);
});

// order-lifecycle-handover-N04
test('N04 stok kurang dan terima setelah batas waktu: status tetap PENDING_SELLER', async ({ request }) => {
  const w = await world(request, { stock: 5 });
  const p = await place(request, w, 2);
  sql(`UPDATE products SET stock=1 WHERE id='${w.tomat}'`);
  await expectError(await act(request, w, p.id, 'accept', { version: 1 }), 409, 'INSUFFICIENT_STOCK', 'Stok tidak mencukupi.');
  expect(status(p.id)).toBe('PENDING_SELLER');
  expect(stock(w.tomat)).toBe(1);
  sql(`UPDATE products SET stock=5 WHERE id='${w.tomat}'`);
  backdate(p.id, 'expires_at', 2);
  await expectError(await act(request, w, p.id, 'accept', { version: 1 }), 409, 'INVALID_STATE_TRANSITION');
  expect(status(p.id)).toBe('PENDING_SELLER');
});

// order-lifecycle-handover-N05
test('N05 validasi: alasan wajib, field tak dikenal, chat 301 karakter, reissue tanpa alasan, penjual sudah dekat', async ({ request }) => {
  const w = await world(request);
  const p = await place(request, w, 1);
  await expectError(await act(request, w, p.id, 'reject', {}), 400, 'VALIDATION_ERROR', 'Alasan penolakan wajib diisi.');
  await expectError(await act(request, w, p.id, 'reject', { reason_code: 'NGAWUR' }), 400, 'VALIDATION_ERROR');
  const unknown = await act(request, w, p.id, 'reject', { reason_code: 'OTHER', foo: 1 });
  const e = await expectError(unknown, 400, 'VALIDATION_ERROR');
  expect(e.error.details?.length).toBeGreaterThan(0);
  expect(status(p.id)).toBe('PENDING_SELLER');

  await advance(request, w, p, 'PREPARING');
  await expectError(await act(request, w, p.id, 'cancel', {}), 400, 'VALIDATION_ERROR', 'Alasan pembatalan wajib diisi.');
  const long = await buyerAct(request, p, 'messages', { body: 'x'.repeat(301) });
  await expectError(long, 400, 'VALIDATION_ERROR');
  expect(sql(`SELECT count(*) FROM order_messages WHERE order_id='${p.id}'`)).toBe('0');

  await ok(await act(request, w, p.id, 'dispatch', { gps: sellerFix(w.c, 40, { ageSecs: 110 }) }));
  await expectError(await act(request, w, p.id, 'handover/reissue', {}), 400, 'VALIDATION_ERROR');
  await ok(await act(request, w, p.id, 'location', { gps: near(w, 120) }));
  await expectError(await buyerAct(request, p, 'cancel', { reason_code: 'TOO_LONG' }), 409, 'INVALID_STATE_TRANSITION', 'Penjual sudah dekat, gunakan komplain saat serah-terima.');
  expect(status(p.id)).toBe('OUT_FOR_DELIVERY');
});

// order-lifecycle-handover-E01
test('E01 pembatalan pembeli: gratis, 299 s, 301 s (strike), saat jauh; produk tanpa stok terlacak', async ({ request }) => {
  const w = await world(request, { stock: 10 });
  // PENDING_SELLER: gratis, tanpa strike.
  const a = await place(request, w, 2);
  await ok(await buyerAct(request, a, 'cancel', { reason_code: 'CHANGED_MIND' }));
  expect(status(a.id)).toBe('CANCELLED_BY_BUYER');
  expect(sql(`SELECT count(*) FROM strikes WHERE order_id='${a.id}'`)).toBe('0');

  // 299 detik setelah ACCEPTED: stok kembali, tanpa strike.
  const b = await place(request, w, 2);
  await advance(request, w, b, 'ACCEPTED');
  expect(stock(w.tomat)).toBe(8);
  backdate(b.id, 'accepted_at', 299);
  await ok(await buyerAct(request, b, 'cancel', { reason_code: 'CHANGED_MIND' }));
  expect(stock(w.tomat)).toBe(10);
  expect(strikes(b.id, 'BUYER_LATE_CANCEL')).toBe(0);

  // 301 detik: strike BUYER_LATE_CANCEL, stok tetap kembali.
  const c = await place(request, w, 2);
  await advance(request, w, c, 'ACCEPTED');
  backdate(c.id, 'accepted_at', 301);
  await ok(await buyerAct(request, c, 'cancel', { reason_code: 'CHANGED_MIND' }));
  expect(strikes(c.id, 'BUYER_LATE_CANCEL')).toBe(1);
  expect(stock(w.tomat)).toBe(10);

  // Dalam perjalanan, penjual masih 850 m dari titik antar: boleh batal, strike ringan.
  const d = await place(request, w, 1);
  await advance(request, w, d, 'OUT_FOR_DELIVERY');
  await ok(await act(request, w, d.id, 'location', { gps: near(w, -850) }));
  await ok(await buyerAct(request, d, 'cancel', { reason_code: 'TOO_LONG' }));
  expect(status(d.id)).toBe('CANCELLED_BY_BUYER');
  expect(strikes(d.id, 'BUYER_CANCEL_IN_DELIVERY')).toBe(1);

  // Produk tanpa stok terlacak: stok tak berubah di terima maupun batal.
  const free = product(w.store, w.cat, 7, false);
  const e = await place(request, w, 1, free);
  await advance(request, w, e, 'ACCEPTED');
  expect(stock(free)).toBe(7);
  await ok(await buyerAct(request, e, 'cancel', { reason_code: 'CHANGED_MIND' }));
  expect(stock(free)).toBe(7);
});

// order-lifecycle-handover-E02
test('E02 transisi SYSTEM: timeout penjual, lewat batas kirim, selesai otomatis; idempoten', async ({ request }) => {
  const w = await world(request, { stock: 10 });
  const a = await place(request, w, 2);
  const missedBefore = Number(sql(`SELECT consecutive_missed_orders FROM stores WHERE id='${w.store}'`));
  backdate(a.id, 'created_at', 601);
  backdate(a.id, 'expires_at', 1);
  expect(await runJob(a.id, 'AUTO_CANCEL_SELLER_TIMEOUT')).toBe('DONE');
  expect(status(a.id)).toBe('AUTO_CANCELLED');
  expect(Number(sql(`SELECT consecutive_missed_orders FROM stores WHERE id='${w.store}'`))).toBe(missedBefore + 1);
  const detail = await data(await request.get(`${API}/buyer/orders/${a.id}`, { headers: buyerHeaders(a) }));
  expect(detail.is_final).toBe(true);
  const hist = sql(`SELECT count(*) FROM order_status_history WHERE order_id='${a.id}'`);
  await runJob(a.id, 'AUTO_CANCEL_SELLER_TIMEOUT');
  expect(sql(`SELECT count(*) FROM order_status_history WHERE order_id='${a.id}'`)).toBe(hist);

  // Lewat batas kirim: stok kembali tepat sekali.
  const b = await place(request, w, 2);
  await advance(request, w, b, 'PREPARING');
  expect(stock(w.tomat)).toBe(8);
  backdate(b.id, 'dispatch_deadline_at', 1);
  await runJob(b.id, 'AUTO_CANCEL_NOT_DISPATCHED');
  expect(status(b.id)).toBe('AUTO_CANCELLED');
  expect(stock(w.tomat)).toBe(10);
  expect(sql(`SELECT bool_or(stock_deducted) FROM order_items WHERE order_id='${b.id}'`)).toBe('f');
  await runJob(b.id, 'AUTO_CANCEL_NOT_DISPATCHED');
  expect(stock(w.tomat)).toBe(10);

  // Jendela komplain habis: COMPLETED oleh SYSTEM.
  const c = await place(request, w, 1);
  await advance(request, w, c, 'OUT_FOR_DELIVERY');
  const { pin } = await pinOf(request, c);
  await ok(await act(request, w, c.id, 'deliver', { pin, gps: near(w, 60) }));
  backdate(c.id, 'complaint_deadline_at', 1);
  await runJob(c.id, 'COMPLETE_ORDER');
  expect(status(c.id)).toBe('COMPLETED');
  expect(sql(`SELECT actor FROM order_status_history WHERE order_id='${c.id}' AND to_status='COMPLETED'`)).toBe('SYSTEM');
});

// order-lifecycle-handover-E03
test('E03 accept ganda dan stok terakhir: tepat satu menang', async ({ request }) => {
  const w = await world(request, { stock: 10 });
  const p = await place(request, w, 2);
  const [r1, r2] = await Promise.all([
    act(request, w, p.id, 'accept', { version: 1 }),
    act(request, w, p.id, 'accept', { version: 1 }),
  ]);
  expect([r1.status(), r2.status()].sort()).toEqual([200, 409]);
  const lost = r1.status() === 409 ? r1 : r2;
  expect((await lost.json()).error.code).toBe('VERSION_CONFLICT');
  expect(stock(w.tomat)).toBe(8);

  const w2 = await world(request, { stock: 1 });
  const x = await place(request, w2, 1);
  const y = await place(request, w2, 1);
  const rs = await Promise.all([act(request, w2, x.id, 'accept', { version: 1 }), act(request, w2, y.id, 'accept', { version: 1 })]);
  expect(rs.map((r) => r.status()).sort()).toEqual([200, 409]);
  const loser = rs.find((r) => r.status() === 409)!;
  expect((await loser.json()).error.code).toBe('INSUFFICIENT_STOCK');
  expect(stock(w2.tomat)).toBe(0);
});

// order-lifecycle-handover-E04
test('E04 override dengan foto; PIN kedaluwarsa lalu reissue', async ({ request }) => {
  const w = await world(request);
  const p = await place(request, w, 1);
  await advance(request, w, p, 'OUT_FOR_DELIVERY');
  const { pin } = await pinOf(request, p);
  const photo = await uploadValid(request, 'seller', w.seller, 'HANDOVER', 'image/jpeg', jpeg());
  await ok(await act(request, w, p.id, 'deliver', { pin, gps: near(w, 310), override_reason: 'Pembeli di seberang sungai', photo_media_id: photo }));
  expect(status(p.id)).toBe('DELIVERED_PAID');
  expect(sql(`SELECT override_reason FROM order_handovers WHERE order_id='${p.id}'`)).toBe('Pembeli di seberang sungai');
  expect(sql(`SELECT photo_media_id IS NOT NULL FROM order_handovers WHERE order_id='${p.id}'`)).toBe('t');

  const q = await place(request, w, 1);
  await advance(request, w, q, 'OUT_FOR_DELIVERY');
  const old = await pinOf(request, q);
  sql(`UPDATE order_handovers SET expires_at = now() - interval '1 minute' WHERE order_id='${q.id}'`);
  await expectError(await act(request, w, q.id, 'deliver', { pin: old.pin, gps: near(w, 60) }), 410, 'PIN_EXPIRED');
  const re = await act(request, w, q.id, 'handover/reissue', { reason: 'PIN lama kedaluwarsa' });
  expect(re.status(), await re.text()).toBe(204);
  const fresh = await pinOf(request, q);
  if (fresh.pin !== old.pin) {
    await expectError(await act(request, w, q.id, 'deliver', { pin: old.pin, gps: near(w, 60) }), 422, 'PIN_INVALID');
  }
  await ok(await act(request, w, q.id, 'deliver', { pin: fresh.pin, gps: near(w, 60) }));
  expect(status(q.id)).toBe('DELIVERED_PAID');
});

// order-lifecycle-handover-E05
test('E05 pengantaran gagal: 10 menit ditolak, 16 menit berhasil dengan bukti dan strike', async ({ request }) => {
  const w = await world(request);
  const p = await place(request, w, 1);
  await advance(request, w, p, 'OUT_FOR_DELIVERY');
  await ok(await act(request, w, p.id, 'location', { gps: near(w, 80) }));
  const photo = await uploadValid(request, 'seller', w.seller, 'DELIVERY_FAIL', 'image/jpeg', jpeg());
  const body = { gps: near(w, 80), note: 'Pembeli tidak ada di tempat', photo_media_id: photo, contact_attempts: 2 };
  backdate(p.id, 'seller_arrived_at', 10 * 60);
  await expectError(await act(request, w, p.id, 'delivery-failed', body), 422, 'DELIVERY_FAILED_TOO_EARLY');
  expect(status(p.id)).toBe('OUT_FOR_DELIVERY');
  backdate(p.id, 'seller_arrived_at', 16 * 60);
  await ok(await act(request, w, p.id, 'delivery-failed', body));
  expect(status(p.id)).toBe('DELIVERY_FAILED');
  expect(Number(sql(`SELECT waited_minutes FROM order_delivery_failures WHERE order_id='${p.id}'`))).toBe(16);
  expect(strikes(p.id, 'BUYER_NO_SHOW')).toBe(1);
});

// order-lifecycle-handover-M01
test('M01 IDOR: penjual/pembeli lain mendapat 404', async ({ request }) => {
  const w = await world(request);
  const other = await world(request);
  const p = await place(request, w, 1);
  await expectError(await act(request, other, p.id, 'accept', { version: 1 }), 404, 'NOT_FOUND');
  await expectError(await request.get(`${API}/seller/orders/${p.id}`, { headers: sellerHeaders(other) }), 404, 'NOT_FOUND');
  const stranger = await registerBuyer(request);
  await expectError(await request.get(`${API}/buyer/orders/${p.id}`, { headers: auth(stranger) }), 404, 'NOT_FOUND');
  await expectError(await request.post(`${API}/buyer/orders/${p.id}/cancel`, { headers: auth(stranger), data: { reason_code: 'OTHER' } }), 404, 'NOT_FOUND');
  expect(status(p.id)).toBe('PENDING_SELLER');
});

// order-lifecycle-handover-M02
test('M02 token pembeli di endpoint penjual: 403 FORBIDDEN_ROLE', async ({ request }) => {
  const w = await world(request);
  const p = await place(request, w, 1);
  await expectError(await request.post(`${API}/seller/orders/${p.id}/accept`, { headers: buyerHeaders(p), data: { version: 1 } }), 403, 'FORBIDDEN_ROLE');
  await expectError(await request.post(`${API}/seller/orders/${p.id}/deliver`, { headers: buyerHeaders(p), data: { pin: '123456', gps: near(w, 60) } }), 403, 'FORBIDDEN_ROLE');
  expect(status(p.id)).toBe('PENDING_SELLER');
});

// order-lifecycle-handover-M03
test('M03 PIN tidak pernah sampai ke penjual, outbox, atau log; bukti serah-terima tersimpan', async ({ request }) => {
  const w = await world(request);
  const p = await place(request, w, 1);
  await advance(request, w, p, 'OUT_FOR_DELIVERY');
  const { pin } = await pinOf(request, p);
  await expectError(await request.get(`${API}/buyer/orders/${p.id}/handover`, { headers: sellerHeaders(w) }), 403, 'FORBIDDEN_ROLE');
  const detail = await request.get(`${API}/seller/orders/${p.id}`, { headers: sellerHeaders(w) });
  expect(Object.keys((await data(detail)).handover)).not.toContain('pin');
  expect(await detail.text()).not.toMatch(new RegExp(`"pin[a-z_]*"|${pin}`));
  expect(sql(`SELECT count(*) FROM notification_outbox WHERE order_id='${p.id}' AND params::text LIKE '%${pin}%'`)).toBe('0');
  await ok(await act(request, w, p.id, 'deliver', { pin, gps: near(w, 60) }));
  expect(sql(`SELECT verified_at IS NOT NULL AND seller_gps IS NOT NULL AND seller_distance_m IS NOT NULL FROM order_handovers WHERE order_id='${p.id}'`)).toBe('t');
  const del = await request.delete(`${API}/seller/orders/${p.id}/handover`, { headers: sellerHeaders(w) });
  expect([404, 405]).toContain(del.status());
});

// order-lifecycle-handover-M04
test('M04 nomor pembeli tersembunyi sampai ACCEPTED', async ({ request }) => {
  const w = await world(request);
  const p = await place(request, w, 1);
  const before = await data(await request.get(`${API}/seller/orders/${p.id}`, { headers: sellerHeaders(w) }));
  expect(before.recipient_phone).toBeUndefined();
  expect(before.address_text).toBeUndefined();
  expect(before.address_summary).toMatch(/km dari toko/);
  await advance(request, w, p, 'ACCEPTED');
  const after = await data(await request.get(`${API}/seller/orders/${p.id}`, { headers: sellerHeaders(w) }));
  expect(after.recipient_phone).toBe('+628123456789');
});
