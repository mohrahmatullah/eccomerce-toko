import { test, expect, type APIResponse } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { API, bearer, expectError, loginNewDevice, registerSeller, sql } from '../../support/api';
import { auth } from '../../support/stores';
import { fix } from '../../support/gps';
import {
  addAddress, addressId, buyerAt, east, getCart, integrity, order, ordersOf, product, putItem, quote, ready, seedOrders, shop,
} from '../../support/checkout';

const data = async (r: APIResponse) => (await r.json()).data;

// cart-checkout-cod-C01 dan C02 ada di Maestro (android); di sini seluruh lintasan API.

// cart-checkout-cod-C03
test('C03 quote 1,5 kg: 27.000 + 3.000 = 30.000 layak, tersimpan di Redis lewat quote_id', async ({ request }) => {
  const s = shop();
  const { b, addr } = await ready(request, s);
  const q = await data(await quote(request, b, addr));
  expect([q.subtotal, q.delivery_fee, q.total_amount]).toEqual([27000, 3000, 30000]);
  expect(q.eligibility).toMatchObject({ eligible: true, reasons: [] }); // cod_blocked_until (fraud-reputation) bertambah sesudah tes ditulis
  expect(q.cod_hint).toBe('Siapkan uang pas Rp 30.000');
  expect(q.quote_id).toMatch(/^[0-9a-f-]{36}$/);
});

// cart-checkout-cod-C04
test('C04 order dari quote valid: 201, kode DDK-YYYYMMDD-XXXX, satu riwayat awal', async ({ request }) => {
  const { b, quoteId } = await ready(request, shop());
  const res = await order(request, b, quoteId);
  expect(res.status(), await res.text()).toBe(201);
  const d = await data(res);
  expect(d.status).toBe('PENDING_SELLER');
  const today = new Date().toISOString().slice(0, 10).replaceAll('-', '');
  expect(d.order_code).toMatch(new RegExp(`^DDK-${today}-[0-9A-F]{4}$`));
  expect(sql(`SELECT count(*) FROM order_status_history WHERE order_id='${d.order_id}' AND from_status IS NULL AND to_status='PENDING_SELLER'`)).toBe('1');
  expect(sql(`SELECT count(*) FROM order_items WHERE order_id='${d.order_id}'`)).toBe('1');
});

// cart-checkout-cod-C05
test('C05 kunci + payload sama: 200 Idempotent-Replay, order sama, satu baris', async ({ request }) => {
  const { b, quoteId } = await ready(request, shop());
  const key = randomUUID();
  const first = await order(request, b, quoteId, key);
  expect(first.status()).toBe(201);
  const again = await order(request, b, quoteId, key);
  expect(again.status(), await again.text()).toBe(200);
  expect(again.headers()['idempotent-replay']).toBe('true');
  expect((await data(again)).order_id).toBe((await data(first)).order_id);
  expect(ordersOf(b.user.id)).toBe(1);
});

// cart-checkout-cod-C06
test('C06 alamat tersimpan muncul di daftar', async ({ request }) => {
  const s = shop();
  const b = await buyerAt(request, s.c);
  const id = await addressId(request, b, s.c);
  const list = await data(await request.get(`${API}/buyer/addresses`, { headers: auth(b) }));
  expect(list.map((a: { id: string }) => a.id)).toContain(id);
  expect(list[0]).toMatchObject({ label: 'Rumah', recipient_phone: '+628123456789', is_default: true });
});

// cart-checkout-cod-C07
test('C07 replace_cart=true mengganti keranjang dengan toko baru', async ({ request }) => {
  const a = shop();
  const b2 = shop();
  const b = await buyerAt(request, a.c);
  expect((await putItem(request, b, a.tomat, { qty: 1.5 })).status()).toBe(200);
  const res = await putItem(request, b, b2.tomat, { qty: 1, replace_cart: true });
  expect(res.status(), await res.text()).toBe(200);
  const cart = await data(res);
  expect(cart.store.id).toBe(b2.store);
  expect(cart.items).toHaveLength(1);
  expect(sql(`SELECT store_id FROM carts WHERE buyer_id='${b.user.id}'`)).toBe(b2.store);
});

// cart-checkout-cod-C08
test('C08 1,5 kg x 18.000: line_total 27.000 (NUMERIC(8,3))', async ({ request }) => {
  const s = shop();
  const b = await buyerAt(request, s.c);
  const cart = await data(await putItem(request, b, s.tomat, { qty: 1.5 }));
  expect(cart.items[0]).toMatchObject({ qty: 1.5, unit_price: 18000, line_total: 27000 });
  expect(sql(`SELECT ci.qty::text FROM cart_items ci JOIN carts c ON c.id=ci.cart_id WHERE c.buyer_id='${b.user.id}'`)).toBe('1.500');
});

// cart-checkout-cod-C09
test('C09 efek samping: job timeout + 2 pengingat, outbox WA (dikirim worker), keranjang kosong, snapshot', async ({ request }) => {
  const s = shop();
  const { b, quoteId } = await ready(request, s);
  const d = await data(await order(request, b, quoteId, randomUUID(), { buyer_note: 'tanpa plastik' }));
  const jobs = sql(`SELECT string_agg(job_type, ',' ORDER BY job_type) FROM jobs WHERE payload->>'order_id'='${d.order_id}'`);
  expect(jobs).toBe('AUTO_CANCEL_SELLER_TIMEOUT,SELLER_REMINDER_1,SELLER_REMINDER_2');
  expect(sql(`SELECT count(*) FROM notification_outbox WHERE order_id='${d.order_id}' AND channel='WHATSAPP'`)).toBe('1');
  expect(sql(`SELECT EXTRACT(EPOCH FROM (expires_at - created_at))::int FROM orders WHERE id='${d.order_id}'`)).toMatch(/^(599|600|601)$/);
  expect(sql(`SELECT product_name || ':' || unit_price || ':' || line_total FROM order_items WHERE order_id='${d.order_id}'`)).toBe('Tomat:18000:27000');
  expect(sql(`SELECT subtotal_amount || ':' || delivery_fee || ':' || total_amount || ':' || buyer_note FROM orders WHERE id='${d.order_id}'`)).toBe('27000:3000:30000:tanpa plastik');
  const cart = await data(await getCart(request, b));
  expect(cart.items).toHaveLength(0);
});

// cart-checkout-cod-C10
test('C10 pembeli TRUSTED: total 500.000 dibuat', async ({ request }) => {
  const s = shop();
  const big = product(s, 'Daging', 100000, 100);
  const b = await buyerAt(request, s.c, 'TRUSTED');
  const addr = await addressId(request, b, s.c);
  await putItem(request, b, big, { qty: 5 });
  const q = await data(await quote(request, b, addr));
  expect(q.total_amount).toBe(503000);
  const res = await order(request, b, q.quote_id);
  expect(res.status(), await res.text()).toBe(201);
});

// cart-checkout-cod-N01
test('N01 subtotal di bawah minimum: eligible=false lalu order 422 BELOW_MIN_ORDER', async ({ request }) => {
  const s = shop();
  const b = await buyerAt(request, s.c);
  const addr = await addressId(request, b, s.c);
  await putItem(request, b, s.tomat, { qty: 0.5 });
  const q = await data(await quote(request, b, addr));
  expect(q.eligibility.reasons).toEqual(['BELOW_MIN_ORDER']);
  await expectError(await order(request, b, q.quote_id), 422, 'BELOW_MIN_ORDER', 'Pesanan di bawah minimum order toko.');
  expect(ordersOf(b.user.id)).toBe(0);
});

// cart-checkout-cod-N02
test('N02 GPS di luar radius: 422 OUT_OF_RADIUS, tanpa order', async ({ request }) => {
  const s = shop();
  const b = await buyerAt(request, { lat: s.c.lat, lng: east(s.c, -6000).lng });
  const addr = await addressId(request, b, s.c);
  await putItem(request, b, s.tomat, { qty: 1.5 });
  const q = await data(await quote(request, b, addr));
  expect(q.eligibility.reasons).toContain('OUT_OF_RADIUS');
  await expectError(await order(request, b, q.quote_id), 422, 'OUT_OF_RADIUS', 'Alamat antar di luar jangkauan toko.');
  expect(ordersOf(b.user.id)).toBe(0);
});

// cart-checkout-cod-N03
test('N03 toko ditutup setelah quote: 409 STORE_CLOSED', async ({ request }) => {
  const s = shop();
  const { b, quoteId } = await ready(request, s);
  sql(`UPDATE stores SET is_open_manual=false WHERE id='${s.store}'`);
  await expectError(await order(request, b, quoteId), 409, 'STORE_CLOSED', 'Toko sedang tutup.');
  expect(ordersOf(b.user.id)).toBe(0);
});

// cart-checkout-cod-N04
test('N04 tier NEW total 200.000: 422 COD_LIMIT_EXCEEDED (Rp 150.000)', async ({ request }) => {
  const s = shop();
  const big = product(s, 'Beras', 40000, 100);
  const b = await buyerAt(request, s.c, 'NEW');
  const addr = await addressId(request, b, s.c);
  await putItem(request, b, big, { qty: 5 });
  const q = await data(await quote(request, b, addr));
  expect(q.eligibility.reasons).toEqual(['COD_LIMIT_EXCEEDED']);
  expect(q.cod_limit).toBe(150000);
  await expectError(await order(request, b, q.quote_id), 422, 'COD_LIMIT_EXCEEDED', 'Total melebihi batas COD akun Anda (Rp 150.000).');
  expect(ordersOf(b.user.id)).toBe(0);
});

// cart-checkout-cod-N05
test('N05 cod_blocked_until di masa depan: 403 COD_BLOCKED', async ({ request }) => {
  const { b, quoteId } = await ready(request, shop());
  sql(`UPDATE buyer_profiles SET cod_blocked_until = now() + interval '1 day' WHERE user_id='${b.user.id}'`);
  await expectError(await order(request, b, quoteId), 403, 'COD_BLOCKED');
  expect(ordersOf(b.user.id)).toBe(0);
});

// cart-checkout-cod-N06 ada di global.spec.ts (jam proses digeser).

// cart-checkout-cod-N07
test('N07 harga berubah setelah quote: 409 PRICE_CHANGED dengan quote baru yang dapat dipakai', async ({ request }) => {
  const s = shop();
  const { b, quoteId } = await ready(request, s);
  sql(`UPDATE products SET price=20000 WHERE id='${s.tomat}'`);
  const res = await order(request, b, quoteId);
  const err = await expectError(res, 409, 'PRICE_CHANGED', 'Harga berubah. Periksa kembali pesanan Anda.');
  expect(ordersOf(b.user.id)).toBe(0);
  const newQuote = err.error.details![0].issue;
  const ok = await order(request, b, newQuote);
  expect(ok.status(), await ok.text()).toBe(201);
  expect((await data(ok)).total_amount).toBe(33000);
});

// cart-checkout-cod-N08
test('N08 qty melebihi stok: 409 INSUFFICIENT_STOCK', async ({ request }) => {
  const s = shop();
  const { b, quoteId } = await ready(request, s);
  sql(`UPDATE products SET stock=1 WHERE id='${s.tomat}'`);
  await expectError(await order(request, b, quoteId), 409, 'INSUFFICIENT_STOCK', 'Stok tidak mencukupi.');
  expect(ordersOf(b.user.id)).toBe(0);
});

// cart-checkout-cod-N09
test('N09 item INACTIVE: 409 ITEM_UNAVAILABLE', async ({ request }) => {
  const s = shop();
  const { b, quoteId } = await ready(request, s);
  sql(`UPDATE products SET status='INACTIVE' WHERE id='${s.tomat}'`);
  await expectError(await order(request, b, quoteId), 409, 'ITEM_UNAVAILABLE', 'Ada produk yang tidak tersedia.');
  expect(ordersOf(b.user.id)).toBe(0);
});

// cart-checkout-cod-N10
test('N10 order ke-4 aktif: 429 ORDER_LIMIT dengan Retry-After', async ({ request }) => {
  const s = shop();
  const { b, quoteId } = await ready(request, s);
  seedOrders(b.user.id, s.store, 3, 'PENDING_SELLER');
  const res = await order(request, b, quoteId);
  await expectError(res, 429, 'ORDER_LIMIT', 'Batas pesanan aktif tercapai.');
  expect(Number(res.headers()['retry-after'])).toBeGreaterThan(0);
  expect(ordersOf(b.user.id)).toBe(3);
});

// cart-checkout-cod-N11
test('N11 kunci sama quote beda: 422 IDEMPOTENCY_KEY_REUSED, tetap satu order', async ({ request }) => {
  const s = shop();
  const { b, addr, quoteId } = await ready(request, s);
  const key = randomUUID();
  expect((await order(request, b, quoteId, key)).status()).toBe(201);
  await putItem(request, b, s.tomat, { qty: 1.5 });
  const q2 = (await data(await quote(request, b, addr))).quote_id;
  await expectError(await order(request, b, q2, key), 422, 'IDEMPOTENCY_KEY_REUSED', 'Kunci idempotensi sudah dipakai untuk permintaan lain.');
  expect(ordersOf(b.user.id)).toBe(1);
});

// cart-checkout-cod-N12
test('N12 qty 100 dan 0,3 ditolak "Jumlah tidak valid." dan keranjang tak berubah', async ({ request }) => {
  const s = shop();
  const b = await buyerAt(request, s.c);
  await putItem(request, b, s.tomat, { qty: 1.5 });
  for (const qty of [100, 0.3]) {
    await expectError(await putItem(request, b, s.tomat, { qty }), 400, 'VALIDATION_ERROR', 'Jumlah tidak valid.');
  }
  expect((await data(await getCart(request, b))).items[0].qty).toBe(1.5);
});

// cart-checkout-cod-N13
test('N13 toko lain tanpa replace_cart: 409 CART_STORE_MISMATCH, keranjang tak berubah', async ({ request }) => {
  const a = shop();
  const other = shop();
  const b = await buyerAt(request, a.c);
  await putItem(request, b, a.tomat, { qty: 1.5 });
  await expectError(await putItem(request, b, other.tomat, { qty: 1 }), 409, 'CART_STORE_MISMATCH', 'Keranjang berisi produk dari toko lain.');
  const cart = await data(await getCart(request, b));
  expect(cart.store.id).toBe(a.store);
  expect(cart.items).toHaveLength(1);
});

// cart-checkout-cod-N14
test('N14 tanpa Idempotency-Key: 400 "Idempotency-Key wajib diisi."', async ({ request }) => {
  const { b, quoteId } = await ready(request, shop());
  await expectError(await order(request, b, quoteId, null), 400, 'VALIDATION_ERROR', 'Idempotency-Key wajib diisi.');
  expect(ordersOf(b.user.id)).toBe(0);
});

// cart-checkout-cod-N15
test('N15 token penjual membuat order: 403 FORBIDDEN_ROLE', async ({ request }) => {
  const seller = await registerSeller(request);
  const res = await request.post(`${API}/buyer/orders`, {
    headers: { ...seller.headers, ...bearer(seller.access_token), ...integrity, 'Idempotency-Key': randomUUID() },
    data: { quote_id: randomUUID(), gps: fix() },
  });
  await expectError(res, 403, 'FORBIDDEN_ROLE', 'Anda tidak memiliki akses.');
});

// cart-checkout-cod-E01
test('E01 dua permintaan serentak dengan kunci sama: tepat satu order', async ({ request }) => {
  const { b, quoteId } = await ready(request, shop());
  const key = randomUUID();
  const [x, y] = await Promise.all([order(request, b, quoteId, key), order(request, b, quoteId, key)]);
  expect([x.status(), y.status()].sort()).toEqual([200, 201]);
  expect((await data(x)).order_id).toBe((await data(y)).order_id);
  expect(ordersOf(b.user.id)).toBe(1);
});

// cart-checkout-cod-E02
test('E02 selisih GPS-alamat 600 m: ADDRESS_CONFIRMATION_REQUIRED, lalu lolos dengan confirm_pin dan tercatat', async ({ request }) => {
  const s = shop();
  const b = await buyerAt(request, east(s.c, 600));
  const addr = await addressId(request, b, s.c);
  await putItem(request, b, s.tomat, { qty: 1.5 });
  const q1 = await data(await quote(request, b, addr));
  expect(q1.address_gps_mismatch).toBe(true);
  await expectError(await order(request, b, q1.quote_id), 422, 'ADDRESS_CONFIRMATION_REQUIRED', 'Konfirmasi titik antar di peta.');
  const q2 = await data(await quote(request, b, addr));
  const res = await order(request, b, q2.quote_id, randomUUID(), { confirm_pin: true });
  expect(res.status(), await res.text()).toBe(201);
  const id = (await data(res)).order_id;
  expect(sql(`SELECT address_gps_mismatch_confirmed FROM orders WHERE id='${id}'`)).toBe('t');
  expect(sql(`SELECT count(*) FROM gps_integrity_events WHERE user_id='${b.user.id}' AND event='ADDRESS_MISMATCH'`)).toBe('1');
});

// cart-checkout-cod-E03
test('E03 order ke-11 hari ini: 429 ORDER_LIMIT harian', async ({ request }) => {
  const s = shop();
  const { b, quoteId } = await ready(request, s);
  seedOrders(b.user.id, s.store, 10, 'COMPLETED');
  const res = await order(request, b, quoteId);
  await expectError(res, 429, 'ORDER_LIMIT', 'Batas pesanan harian tercapai.');
  expect(Number(res.headers()['retry-after'])).toBeGreaterThan(0);
});

// cart-checkout-cod-E04
test('E04 GPS dalam radius, alamat luar: 422 OUT_OF_RADIUS', async ({ request }) => {
  const s = shop();
  const b = await buyerAt(request, s.c);
  const far = await addressId(request, b, east(s.c, 5000));
  await putItem(request, b, s.tomat, { qty: 1.5 });
  const q = await data(await quote(request, b, far));
  expect(q.eligibility.reasons).toContain('OUT_OF_RADIUS');
  await expectError(await order(request, b, q.quote_id), 422, 'OUT_OF_RADIUS', 'Alamat antar di luar jangkauan toko.');
  expect(ordersOf(b.user.id)).toBe(0);
});

// cart-checkout-cod-E05
test('E05 31 baris: 400 "Maksimal 30 jenis produk per pesanan."', async ({ request }) => {
  const s = shop();
  const b = await buyerAt(request, s.c);
  const addr = await addressId(request, b, s.c);
  for (let i = 0; i < 31; i++) {
    const p = product(s, `Item ${i}`, 1000, 50);
    expect((await putItem(request, b, p, { qty: 1 })).status()).toBe(200);
  }
  await expectError(await quote(request, b, addr), 400, 'VALIDATION_ERROR', 'Maksimal 30 jenis produk per pesanan.');
  expect(ordersOf(b.user.id)).toBe(0);
});

// cart-checkout-cod-E06
test('E06 login di perangkat lain: keranjang yang sama', async ({ request }) => {
  const s = shop();
  const b = await buyerAt(request, s.c);
  await putItem(request, b, s.tomat, { qty: 1.5 });
  const other = await loginNewDevice(request, b.phone);
  const res = await request.get(`${API}/buyer/cart`, { headers: { ...other.headers, ...bearer(other.access_token) } });
  expect((await data(res)).items[0]).toMatchObject({ product_id: s.tomat, qty: 1.5, line_total: 27000 });
});

// cart-checkout-cod-E07
test('E07 catatan 201 karakter ditolak; catatan <= 200 disimpan tanpa karakter kontrol', async ({ request }) => {
  const { b, quoteId } = await ready(request, shop());
  await expectError(await order(request, b, quoteId, randomUUID(), { buyer_note: 'x'.repeat(201) }), 400, 'VALIDATION_ERROR', 'Catatan maksimal 200 karakter.');
  const res = await order(request, b, quoteId, randomUUID(), { buyer_note: '<b>pagi</b>\u0007' });
  expect(res.status(), await res.text()).toBe(201);
  expect(sql(`SELECT buyer_note FROM orders WHERE id='${(await data(res)).order_id}'`)).toBe('<b>pagi</b>');
});

// cart-checkout-cod-E08
test('E08 alamat ke-11: 409 ALREADY_EXISTS "Maksimal 10 alamat."', async ({ request }) => {
  const s = shop();
  const b = await buyerAt(request, s.c);
  for (let i = 0; i < 10; i++) await addressId(request, b, s.c);
  await expectError(await addAddress(request, b, s.c), 409, 'ALREADY_EXISTS', 'Maksimal 10 alamat.');
  expect(sql(`SELECT count(*) FROM buyer_addresses WHERE user_id='${b.user.id}' AND deleted_at IS NULL`)).toBe('10');
});

// cart-checkout-cod-M01
test('M01 token penjual membaca keranjang: 403 FORBIDDEN_ROLE tanpa data', async ({ request }) => {
  const seller = await registerSeller(request);
  const res = await request.get(`${API}/buyer/cart`, { headers: { ...seller.headers, ...bearer(seller.access_token) } });
  await expectError(res, 403, 'FORBIDDEN_ROLE', 'Anda tidak memiliki akses.');
});

// cart-checkout-cod-M02
test('M02 unit_price dari klien: 400 "Field tidak dikenal.", keranjang tak berubah', async ({ request }) => {
  const s = shop();
  const b = await buyerAt(request, s.c);
  await putItem(request, b, s.tomat, { qty: 1.5 });
  await expectError(await putItem(request, b, s.tomat, { qty: 1, unit_price: 1 }), 400, 'VALIDATION_ERROR', 'Field tidak dikenal.');
  expect((await data(await getCart(request, b))).items[0].qty).toBe(1.5);
});

// cart-checkout-cod-M03
test('M03 total_amount dari klien pada order: 400 "Field tidak dikenal."', async ({ request }) => {
  const { b, quoteId } = await ready(request, shop());
  await expectError(await order(request, b, quoteId, randomUUID(), { total_amount: 1 }), 400, 'VALIDATION_ERROR', 'Field tidak dikenal.');
  expect(ordersOf(b.user.id)).toBe(0);
});

// cart-checkout-cod-M04
test('M04 quote dipakai dua kali: 410 QUOTE_EXPIRED, tetap satu order', async ({ request }) => {
  const { b, quoteId } = await ready(request, shop());
  expect((await order(request, b, quoteId)).status()).toBe(201);
  await expectError(await order(request, b, quoteId), 410, 'QUOTE_EXPIRED', 'Penawaran sudah kedaluwarsa. Hitung ulang.');
  expect(ordersOf(b.user.id)).toBe(1);
});

// cart-checkout-cod-M05
test('M05 akun BLACKLISTED tidak dapat memesan: sesi sudah tidak berlaku (401), tanpa order', async ({ request }) => {
  const { b, quoteId } = await ready(request, shop());
  sql(`UPDATE users SET status='BLACKLISTED' WHERE id='${b.user.id}'`);
  const res = await order(request, b, quoteId);
  expect([401, 403]).toContain(res.status());
  expect(ordersOf(b.user.id)).toBe(0);
});

// cart-checkout-cod-M06
test('M06 is_mock=true dengan policy BLOCK: 403 MOCK_LOCATION_DETECTED, tanpa order', async ({ request }) => {
  const { b, quoteId } = await ready(request, shop());
  const res = await order(request, b, quoteId, randomUUID(), { gps: { ...b.gps, captured_at: new Date().toISOString(), is_mock: true } });
  await expectError(res, 403, 'MOCK_LOCATION_DETECTED', 'Matikan aplikasi lokasi palsu.');
  expect(ordersOf(b.user.id)).toBe(0);
});

// cart-checkout-cod-M07
test('M07 address_id milik pembeli lain: 404 NOT_FOUND, tanpa quote', async ({ request }) => {
  const s = shop();
  const owner = await buyerAt(request, s.c);
  const foreign = await addressId(request, owner, s.c);
  const b = await buyerAt(request, s.c);
  await putItem(request, b, s.tomat, { qty: 1.5 });
  await expectError(await quote(request, b, foreign), 404, 'NOT_FOUND', 'Data tidak ditemukan.');
});
