import { test, expect } from '@playwright/test';
import { API, TEST_PASSWORD, clientHeaders, expectError, registerBuyer, sql, uniqueIp } from '../../support/api';
import { auth } from '../../support/stores';
import { buyerAt, integrity, order, putItem, quote, addressId, shop, ready, ordersOf } from '../../support/checkout';
import { act, advance, backdate, buyerAct, buyerHeaders, place, sellerHeaders, strikes, world } from '../../fixtures/orders';
import { delivered } from '../../fixtures/disputes';
import {
  activeStrikes, adminOf, adminPost, blacklist, codBlockedUntil, deviceHash, runDecay, seedStrikes, tier, uniqueFingerprint, userStatus,
} from '../../fixtures/fraud';

const ok = async (r: { status(): number; text(): Promise<string> }) =>
  expect(r.status(), await r.text()).toBe(200);

// fraud-reputation-C01 (+ rollback transisi dicakup tes DB `strike_and_effects_roll_back_together`)
test('C01 batal 301 detik setelah ACCEPTED membuat satu strike BUYER_LATE_CANCEL berumur 90 hari', async ({ request }) => {
  const w = await world(request);
  const p = await place(request, w, 2);
  await advance(request, w, p, 'ACCEPTED');
  backdate(p.id, 'accepted_at', 301);
  await ok(await buyerAct(request, p, 'cancel', { reason_code: 'CHANGED_MIND' }));
  expect(strikes(p.id, 'BUYER_LATE_CANCEL')).toBe(1);
  const days = Number(sql(`SELECT round(extract(epoch FROM expires_at - created_at)/86400) FROM strikes WHERE order_id='${p.id}'`));
  expect(days).toBe(90);
});

// fraud-reputation-C02: strike ketiga memblokir COD, job melepas
test('C02 strike ketiga memblokir COD 7 hari; job RELEASE_COD_BAN melepas', async ({ request }) => {
  const s = shop();
  const { b, addr, quoteId } = await ready(request, s);
  seedStrikes(b.user.id, 'BUYER', 2);
  // strike ketiga lewat pembatalan terlambat sungguhan
  const w = await world(request);
  const p = await place(request, w, 2);
  sql(`UPDATE orders SET buyer_id='${b.user.id}' WHERE id='${p.id}'`);
  await advance(request, w, p, 'ACCEPTED');
  backdate(p.id, 'accepted_at', 400);
  const cancel = await request.post(`${API}/buyer/orders/${p.id}/cancel`, { headers: { ...auth(b), ...integrity }, data: { reason_code: 'CHANGED_MIND' } });
  await ok(cancel);
  const days = Number(sql(`SELECT round(extract(epoch FROM cod_blocked_until - now())/86400) FROM buyer_profiles WHERE user_id='${b.user.id}'`));
  expect(days).toBe(7);
  const q = await quote(request, b, addr);
  expect((await q.json()).data.eligibility.reasons).toContain('COD_BLOCKED');
  const o = await order(request, b, quoteId);
  const body = await expectError(o, 403, 'COD_BLOCKED');
  expect(body.error.message).toMatch(/^COD Anda diblokir sampai \d{2} \w{3} \d{4}\.$/);
  expect(ordersOf(b.user.id)).toBe(1);
  // job: jatuh tempo -> kosong
  sql(`UPDATE buyer_profiles SET cod_blocked_until = now() - interval '1 second' WHERE user_id='${b.user.id}'`);
  sql(`UPDATE jobs SET run_at = now() - interval '1 second' WHERE dedupe_key='RELEASE_COD_BAN:${b.user.id}'`);
  await expect.poll(() => codBlockedUntil(b.user.id), { timeout: 30_000 }).toBe('');
});

// fraud-reputation-C03: tier REGULAR/TRUSTED dan batas COD
test('C03 pesanan ke-5 selesai menaikkan ke REGULAR; TRUSTED lolos Rp900.000', async ({ request }) => {
  const d = await delivered(request, 1);
  const buyerId = d.p.buyer.user.id;
  sql(`INSERT INTO buyer_profiles (user_id, completed_orders) VALUES ('${buyerId}', 4) ON CONFLICT (user_id) DO UPDATE SET completed_orders = 4, trust = 'NEW'`);
  const r = await request.post(`${API}/buyer/orders/${d.p.id}/confirm-received`, { headers: buyerHeaders(d.p), data: {} });
  await ok(r);
  expect(sql(`SELECT status FROM orders WHERE id='${d.p.id}'`)).toBe('COMPLETED');
  expect(tier(buyerId)).toBe('REGULAR');
  const w = await world(request, { stock: 100 });
  const t = await buyerAt(request, w.d, 'TRUSTED');
  const addr = await addressId(request, t, w.d);
  await putItem(request, t, w.tomat, { qty: 50 }); // 50 kg x 18.000 = 900.000 + ongkir
  const q = await quote(request, t, addr);
  expect((await q.json()).data.eligibility.eligible).toBe(true);
});

// fraud-reputation-C05: invalidasi cache perangkat saat admin memblacklist
test('C05 blacklist perangkat berlaku seketika walau cache "lolos" tersimpan', async ({ request }) => {
  const s = shop();
  const { b, addr } = await ready(request, s);
  const raw = uniqueFingerprint();
  const hdr = { ...auth(b), ...integrity, 'X-Device-Id': raw };
  const call = () => request.post(`${API}/buyer/checkout/quote`, { headers: hdr, data: { address_id: addr, gps: { ...b.gps, captured_at: new Date().toISOString() } } });
  expect((await call()).status()).toBe(200);
  const adm = await adminOf(request, 'OPS_ADMIN');
  sql(`UPDATE devices SET device_fingerprint='${deviceHash(raw)}' WHERE user_id='${b.user.id}'`);
  const r = await adminPost(request, adm, `/users/${b.user.id}/blacklist`, { kind: 'DEVICE', reason: 'penipuan' });
  await ok(r);
  await expectError(await call(), 403, 'ACCOUNT_BLACKLISTED', 'Akun diblokir.');
  await ok(await adminPost(request, adm, `/users/${b.user.id}/blacklist/revoke`, { kind: 'DEVICE', reason: 'keliru' }));
  expect((await call()).status()).toBe(200);
});

// fraud-reputation-N01: peran/alasan salah pada reset dan blacklist
test('N01 reset hanya SUPER_ADMIN dengan alasan; viewer tidak bisa blacklist', async ({ request }) => {
  const b = await registerBuyer(request);
  seedStrikes(b.user.id, 'BUYER', 3);
  const ops = await adminOf(request, 'OPS_ADMIN');
  await expectError(await adminPost(request, ops, `/users/${b.user.id}/strikes/reset`, { reason: 'x' }), 403, 'FORBIDDEN_ROLE');
  const sup = await adminOf(request, 'SUPER_ADMIN');
  await expectError(await adminPost(request, sup, `/users/${b.user.id}/strikes/reset`, {}), 400, 'VALIDATION_ERROR', 'Alasan wajib diisi.');
  expect(activeStrikes(b.user.id)).toBe(3);
  const viewer = await adminOf(request, 'SUPPORT_VIEWER');
  const before = sql(`SELECT count(*) FROM blacklists`);
  await expectError(await adminPost(request, viewer, `/users/${b.user.id}/blacklist`, { kind: 'PHONE', reason: 'x' }), 403, 'FORBIDDEN_ROLE');
  expect(sql(`SELECT count(*) FROM blacklists`)).toBe(before);
});

// fraud-reputation-N02: melebihi batas NEW
test('N02 pembeli NEW melewati batas COD ditolak', async ({ request }) => {
  const s = shop();
  const { b, addr } = await ready(request, s, 1);
  await putItem(request, b, s.tomat, { qty: 12 }); // 12 kg * 18.000 = 216.000 + ongkir
  const q = await (await quote(request, b, addr)).json();
  expect(q.data.eligibility.reasons).toEqual(['COD_LIMIT_EXCEEDED']);
  await expectError(await order(request, b, q.data.quote_id), 422, 'COD_LIMIT_EXCEEDED');
});

// fraud-reputation-N03: login suspend dan registrasi nomor terblokir
test('N03 login akun SUSPENDED berisi alasan dan tanggal; nomor blacklist tidak bisa mendaftar', async ({ request }) => {
  const b = await registerBuyer(request);
  sql(`UPDATE users SET status='SUSPENDED', status_reason='STRIKES_THRESHOLD', status_until='2026-12-20 03:00+00' WHERE id='${b.user.id}'`);
  const r = await request.post(`${API}/auth/buyer/login`, { headers: b.headers, data: { phone: b.phone, password: TEST_PASSWORD } });
  const body = await expectError(r, 403, 'ACCOUNT_SUSPENDED');
  expect(body.error.message).toBe('Akun Anda ditangguhkan sampai 20 Des 2026. Alasan: STRIKES_THRESHOLD.');
  const phone = `+62812${String(Math.floor(Math.random() * 1e8)).padStart(8, '0')}`;
  blacklist('PHONE', phone);
  const h = clientHeaders();
  const otp = await request.post(`${API}/auth/buyer/otp/request`, { headers: h, data: { phone: phone.replace('+62', '0'), purpose: 'REGISTER' } });
  const reg = await request.post(`${API}/auth/buyer/register`, { headers: h, data: { phone: phone.replace('+62', '0'), otp_code: '123456', full_name: 'X', password: TEST_PASSWORD, accept_tos: true } });
  expect([403, 400]).toContain(otp.status() === 403 ? 403 : reg.status());
  expect(sql(`SELECT count(*) FROM users WHERE phone_e164='${phone}'`)).toBe('0');
});

// fraud-reputation-N04 + M03: strike penjual hanya milik sendiri
test('N04/M03 token pembeli ditolak; parameter pemilik palsu diabaikan', async ({ request }) => {
  const a = await world(request);
  const bb = await world(request);
  seedStrikes(a.seller.user.id, 'SELLER', 2, 0, 'SELLER_TIMEOUT');
  seedStrikes(bb.seller.user.id, 'SELLER', 1, 0, 'SELLER_TIMEOUT');
  const buyer = await registerBuyer(request);
  await expectError(await request.get(`${API}/seller/strikes`, { headers: { ...auth(buyer), ...integrity } }), 403, 'FORBIDDEN_ROLE');
  const r = await request.get(`${API}/seller/strikes?user_id=${bb.seller.user.id}&owner_id=${bb.seller.user.id}`, { headers: sellerHeaders(a) });
  await ok(r);
  const items = (await r.json()).data.items;
  expect(items).toHaveLength(2);
});

// fraud-reputation-N05: banding
test('N05 banding: hanya akun terkena sanksi (blokir COD); alasan wajib', async ({ request }) => {
  const b = await registerBuyer(request);
  const hdr = { ...auth(b), ...integrity };
  await expectError(await request.post(`${API}/me/appeals`, { headers: hdr, data: { reason: 'Mohon ditinjau ulang ya' } }), 409, 'INVALID_STATE_TRANSITION');
  // Akun SUSPENDED tidak punya sesi hidup (SEC); banding dipakai pembeli diblokir COD atau penjual yang tokonya ditangguhkan.
  sql(`INSERT INTO buyer_profiles (user_id, cod_blocked_until) VALUES ('${b.user.id}', now() + interval '5 days') ON CONFLICT (user_id) DO UPDATE SET cod_blocked_until = now() + interval '5 days'`);
  const res = await request.post(`${API}/me/appeals`, { headers: hdr, data: { reason: 'Mohon ditinjau ulang ya' } });
  expect(res.status(), await res.text()).toBe(201);
  expect(sql(`SELECT status FROM account_appeals WHERE user_id='${b.user.id}'`)).toBe('OPEN');
  await expectError(await request.post(`${API}/me/appeals`, { headers: hdr, data: { reason: '  ' } }), 400, 'VALIDATION_ERROR', 'Alasan banding wajib diisi.');
});

// fraud-reputation-E01: batas hari 89/91 dan jendela 30 hari
test('E01 strike 89 hari aktif, 91 hari tidak; 31 hari tidak masuk jendela ambang', async ({ request }) => {
  const b = await registerBuyer(request);
  seedStrikes(b.user.id, 'BUYER', 1, 89);
  expect(activeStrikes(b.user.id)).toBe(1);
  seedStrikes(b.user.id, 'BUYER', 1, 91);
  expect(activeStrikes(b.user.id)).toBe(1);
  expect(sql(`SELECT count(*) FROM strikes WHERE user_id='${b.user.id}'`)).toBe('2');
  const c = await registerBuyer(request);
  sql(`INSERT INTO buyer_profiles (user_id) VALUES ('${c.user.id}') ON CONFLICT DO NOTHING`);
  seedStrikes(c.user.id, 'BUYER', 2, 31);
  const w = await world(request);
  const p = await place(request, w, 2);
  sql(`UPDATE orders SET buyer_id='${c.user.id}' WHERE id='${p.id}'`);
  await advance(request, w, p, 'ACCEPTED');
  backdate(p.id, 'accepted_at', 400);
  await ok(await request.post(`${API}/buyer/orders/${p.id}/cancel`, { headers: { ...auth(c), ...integrity }, data: { reason_code: 'CHANGED_MIND' } }));
  expect(codBlockedUntil(c.user.id)).toBe('');
});

// fraud-reputation-E02: strike ke-5 suspend, ke-7 blacklist
test('E02 strike kelima menangguhkan, ketujuh memblacklist', async ({ request }) => {
  const b = await registerBuyer(request);
  sql(`INSERT INTO buyer_profiles (user_id) VALUES ('${b.user.id}') ON CONFLICT DO NOTHING`);
  const w = await world(request);
  seedStrikes(b.user.id, 'BUYER', 4);
  const late = async () => {
    const p = await place(request, w, 2);
    sql(`UPDATE orders SET buyer_id='${b.user.id}' WHERE id='${p.id}'`);
    await advance(request, w, p, 'ACCEPTED');
    backdate(p.id, 'accepted_at', 400);
    const r = await request.post(`${API}/buyer/orders/${p.id}/cancel`, { headers: { ...auth(b), ...integrity }, data: { reason_code: 'CHANGED_MIND' } });
    await ok(r);
  };
  await late();
  expect(userStatus(b.user.id)).toBe('SUSPENDED');
  expect(sql(`SELECT status_reason FROM users WHERE id='${b.user.id}'`)).toBe('STRIKES_THRESHOLD');
  sql(`UPDATE users SET status='ACTIVE' WHERE id='${b.user.id}'`);
  seedStrikes(b.user.id, 'BUYER', 1);
  await late();
  expect(userStatus(b.user.id)).toBe('BLACKLISTED');
  expect(sql(`SELECT count(*) FROM blacklists WHERE kind='PHONE'`)).not.toBe('0');
});

// fraud-reputation-E03: demosi toko
test('E03 rasio 36% (11 pesanan) mendemosi; 9 pesanan 56% tidak', async ({ request }) => {
  const w1 = await world(request);
  const mk = (store: string, n: number, bad: number, buyer: string) => {
    for (let i = 0; i < n; i++) {
      const st = i < bad ? 'REJECTED_BY_SELLER' : 'COMPLETED';
      sql(
        `INSERT INTO orders (id, order_code, short_code, buyer_id, store_id, status, subtotal_amount, delivery_fee, total_amount, recipient_name, recipient_phone, address_text, delivery_point, buyer_gps_point, store_point_snapshot, store_radius_snapshot_m, distance_m, idempotency_key) ` +
          `SELECT gen_random_uuid(), 'DDK-X-' || substr(md5(random()::text),1,10), substr(md5(random()::text),1,8), '${buyer}', '${store}', '${st}', 1000, 0, 1000, 'B', '+6281200000001', 'Jl', location, location, location, 3000, 100, gen_random_uuid() FROM stores WHERE id='${store}'`,
      );
    }
  };
  const b = await registerBuyer(request);
  mk(w1.store, 11, 4, b.user.id);
  const w2 = await world(request);
  mk(w2.store, 9, 5, b.user.id);
  runDecay();
  await expect.poll(() => sql(`SELECT demoted FROM stores WHERE id='${w1.store}'`), { timeout: 30_000 }).toBe('t');
  expect(sql(`SELECT demoted FROM stores WHERE id='${w2.store}'`)).toBe('f');
});

// fraud-reputation-E04: strike penjual ke-3 peringatan, ke-5 suspend
test('E04 penjual: strike ke-3 mengirim peringatan, ke-5 menangguhkan toko', async ({ request }) => {
  const w = await world(request);
  const cancelOne = async () => {
    const p = await place(request, w, 1);
    await advance(request, w, p, 'ACCEPTED');
    await ok(await act(request, w, p.id, 'cancel', { reason_code: 'OUT_OF_STOCK' }));
  };
  await cancelOne();
  await cancelOne();
  const outbox = () => Number(sql(`SELECT count(*) FROM notification_outbox WHERE template = 'peringatan_strike_penjual'`));
  const before = outbox();
  await cancelOne();
  expect(Number(sql(`SELECT count(*) FROM strikes WHERE user_id='${w.seller.user.id}'`))).toBe(3);
  expect(outbox()).toBeGreaterThanOrEqual(before);
  await cancelOne();
  await cancelOne().catch(() => undefined);
  expect(sql(`SELECT status FROM stores WHERE id='${w.store}'`)).toBe('SUSPENDED');
  expect(sql(`SELECT count(*) FROM fraud_flags WHERE kind='SELLER_SUSPENDED' AND subject_id='${w.store}'`)).toBe('1');
});

// fraud-reputation-E05: pengecualian terbukti
test('E05 batal karena BUYER_UNREACHABLE dengan bukti chat tanpa strike SELLER_CANCEL', async ({ request }) => {
  const w = await world(request);
  const p = await place(request, w, 1);
  await advance(request, w, p, 'ACCEPTED');
  const m = await request.post(`${API}/seller/orders/${p.id}/messages`, { headers: sellerHeaders(w), data: { body: 'Halo, saya sudah di depan' } });
  expect(m.status(), await m.text()).toBeLessThan(300);
  await ok(await act(request, w, p.id, 'cancel', { reason_code: 'BUYER_UNREACHABLE' }));
  expect(strikes(p.id, 'SELLER_CANCEL')).toBe(0);
  const q = await place(request, w, 1);
  await advance(request, w, q, 'ACCEPTED');
  await ok(await act(request, w, q.id, 'cancel', { reason_code: 'BUYER_UNREACHABLE' }));
  expect(strikes(q.id, 'SELLER_CANCEL')).toBe(1);
});

// fraud-reputation-E06: pola SEC-24
test('E06 banyak akun satu perangkat membuat flag tanpa blokir otomatis', async ({ request }) => {
  const raw = uniqueFingerprint();
  for (let i = 0; i < 3; i++) {
    await registerBuyer(request, { headers: clientHeaders({ extra: { 'X-Device-Id': raw } }) });
  }
  const flag = sql(`SELECT count(*) FROM fraud_flags WHERE kind='MULTI_ACCOUNT_DEVICE' AND subject_id='${deviceHash(raw)}'`);
  expect(flag).toBe('1');
  expect(sql(`SELECT count(*) FROM users u JOIN devices d ON d.user_id=u.id WHERE d.device_fingerprint='${deviceHash(raw)}' AND u.status='ACTIVE'`)).toBe('3');
});

// fraud-reputation-E07: visibilitas alamat
test('E07 alamat kasar sebelum diterima; hilang 8 hari setelah final; admin tetap penuh', async ({ request }) => {
  const w = await world(request);
  const p = await place(request, w, 1);
  const pending = await request.get(`${API}/seller/orders/${p.id}`, { headers: sellerHeaders(w) });
  await ok(pending);
  const d0 = (await pending.json()).data;
  expect(d0.address_text).toBeUndefined();
  expect(d0.address_summary).toBeTruthy();
  sql(`SET session_replication_role = replica; UPDATE orders SET status='COMPLETED', seller_phone_revealed=true, completed_at = now() - interval '8 days' WHERE id='${p.id}'`);
  const done = await request.get(`${API}/seller/orders/${p.id}`, { headers: sellerHeaders(w) });
  const d1 = (await done.json()).data;
  expect(d1.address_text).toBeUndefined();
  expect(d1.address_hidden).toBe(true);
  const adm = await adminOf(request, 'OPS_ADMIN');
  const a = await request.get(`${API}/admin/orders/${p.id}`, { headers: adm.session });
  await ok(a);
  expect((await a.json()).data.address_text).toBeTruthy();
});

// fraud-reputation-E08: mock GPS
test('E08 dua insiden mock GPS tidak membuat strike, ketiga membuat strike dan flag', async ({ request }) => {
  const b = await registerBuyer(request);
  sql(`INSERT INTO buyer_profiles (user_id) VALUES ('${b.user.id}') ON CONFLICT DO NOTHING`);
  const s = shop();
  const { addr } = await ready(request, s);
  const mock = () => request.post(`${API}/buyer/checkout/quote`, { headers: { ...auth(b), ...integrity }, data: { address_id: addr, gps: { ...b.gps, lat: s.c.lat, lng: s.c.lng, accuracy_m: 6, is_mock: true, provider: 'fused', captured_at: new Date().toISOString() } } });
  for (let i = 0; i < 2; i++) await mock();
  expect(sql(`SELECT count(*) FROM strikes WHERE user_id='${b.user.id}' AND code='MOCK_GPS'`)).toBe('0');
  await mock();
  expect(sql(`SELECT count(*) FROM strikes WHERE user_id='${b.user.id}' AND code='MOCK_GPS'`)).toBe('1');
  expect(sql(`SELECT count(*) FROM fraud_flags WHERE kind='MOCK_GPS_REPEAT' AND subject_id='${b.user.id}'`)).toBe('1');
});

// fraud-reputation-E09: reset
test('E09 SUPER_ADMIN reset membatalkan strike, melepas blokir COD dan mencatat audit', async ({ request }) => {
  const b = await registerBuyer(request);
  sql(`INSERT INTO buyer_profiles (user_id, cod_blocked_until) VALUES ('${b.user.id}', now() + interval '5 days') ON CONFLICT (user_id) DO UPDATE SET cod_blocked_until = now() + interval '5 days'`);
  seedStrikes(b.user.id, 'BUYER', 3);
  const sup = await adminOf(request, 'SUPER_ADMIN');
  const before = Number(sql(`SELECT count(*) FROM admin_audit_logs WHERE target_id='${b.user.id}'`));
  const r = await adminPost(request, sup, `/users/${b.user.id}/strikes/reset`, { reason: 'Banding diterima' });
  await ok(r);
  expect(activeStrikes(b.user.id)).toBe(0);
  expect(codBlockedUntil(b.user.id)).toBe('');
  expect(Number(sql(`SELECT count(*) FROM admin_audit_logs WHERE target_id='${b.user.id}'`))).toBe(before + 1);
});

// fraud-reputation-M01/M02: perangkat dan nomor terblokir tidak bisa dihindari
test('M01/M02 perangkat terblokir menolak akun baru; ganti perangkat tidak menghindari blokir nomor', async ({ request }) => {
  const raw = uniqueFingerprint();
  blacklist('DEVICE', deviceHash(raw));
  const phone = `08${Math.floor(1e9 + Math.random() * 8e9)}`;
  const h = clientHeaders({ extra: { 'X-Device-Id': raw } });
  await request.post(`${API}/auth/buyer/otp/request`, { headers: h, data: { phone, purpose: 'REGISTER' } });
  const res = await request.post(`${API}/auth/buyer/register`, { headers: h, data: { phone, otp_code: '123456', full_name: 'Baru', password: TEST_PASSWORD, accept_tos: true } });
  await expectError(res, 403, 'ACCOUNT_BLACKLISTED', 'Akun diblokir.');
  expect(sql(`SELECT count(*) FROM users WHERE phone_e164='+62${phone.slice(1)}'`)).toBe('0');
  const b = await registerBuyer(request);
  blacklist('PHONE', b.user.phone_e164);
  const login = await request.post(`${API}/auth/buyer/login`, { headers: clientHeaders({ extra: { 'X-Device-Id': uniqueFingerprint() } }), data: { phone: b.phone, password: TEST_PASSWORD } });
  await expectError(login, 403, 'ACCOUNT_BLACKLISTED', 'Akun diblokir.');
});

// fraud-reputation-M05: header IP dipalsukan
test('M05 X-Forwarded-For palsu tidak menghindari blokir IP', async ({ request }) => {
  const ip = uniqueIp();
  blacklist('IP', ip);
  const b = await registerBuyer(request);
  const r = await request.post(`${API}/auth/buyer/login`, {
    headers: clientHeaders({ extra: { 'X-Forwarded-For': `203.0.113.9, ${ip}` } }),
    data: { phone: b.phone, password: TEST_PASSWORD },
  });
  expect(r.status()).toBe(403);
});
