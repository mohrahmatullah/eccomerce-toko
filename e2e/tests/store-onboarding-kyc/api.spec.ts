import { test, expect } from '@playwright/test';
import { API, expectError, makeAdmin, registerBuyer, registerSeller, sql, uniqueLocalPhone } from '../../support/api';
import { auth, createActiveStore, createStore, integrity, onboardingPayload } from '../../support/stores';
import { fix } from '../../support/gps';

const get = (r: { json(): Promise<any> }) => r.json().then((j) => j.data);

// store-onboarding-kyc-C03
test('C03 onboarding lalu admin hanya melihat 4 digit NIK; ktp_enc terisi', async ({ request }) => {
  const admin = await makeAdmin(request, 'OPS_ADMIN');
  const s = await createStore(request);
  const res = await request.get(`${API}/admin/stores/${s.storeId}`, { headers: admin.session });
  expect(res.status()).toBe(200);
  const text = await res.text();
  expect(text).toContain(s.nik.slice(-4));
  expect(text).not.toContain(s.nik);
  expect(sql(`SELECT ktp_enc IS NOT NULL FROM stores WHERE id='${s.storeId}'`)).toBe('t');
  expect(sql(`SELECT status FROM stores WHERE id='${s.storeId}'`)).toBe('PENDING_REVIEW');
});

// store-onboarding-kyc-C08 + audit dan outbox
test('C08 admin menyetujui: ACTIVE, audit log dan outbox tertulis', async ({ request }) => {
  const admin = await makeAdmin(request, 'OPS_ADMIN');
  const s = await createStore(request);
  const res = await request.post(`${API}/admin/stores/${s.storeId}/approve`, { headers: admin.session, data: {} });
  expect(res.status()).toBe(200);
  expect(sql(`SELECT status FROM stores WHERE id='${s.storeId}'`)).toBe('ACTIVE');
  expect(sql(`SELECT count(*) FROM admin_audit_logs WHERE target_id='${s.storeId}' AND action='STORE_APPROVE'`)).toBe('1');
  expect(sql(`SELECT count(*) FROM notification_outbox WHERE template='toko_disetujui' AND to_user_id='${s.seller.user.id}'`)).toBe('1');
});

// store-onboarding-kyc-C07 dan C10, N07
test('C07/C10/N07 lokasi: diajukan, cooldown 409, disetujui admin', async ({ request }) => {
  const admin = await makeAdmin(request, 'OPS_ADMIN');
  const s = await createActiveStore(request, admin);
  const put = (lat: number, lng: number) =>
    request.put(`${API}/seller/store/location`, { headers: { ...auth(s.seller), ...integrity }, data: fix({ lat, lng }) });
  expect((await put(-6.1867, 106.8343)).status()).toBe(200);
  expect(sql(`SELECT pending_location IS NOT NULL FROM stores WHERE id='${s.storeId}'`)).toBe('t');
  await expectError(await put(-6.1868, 106.8344), 409, 'LOCATION_CHANGE_COOLDOWN');
  const ok = await request.post(`${API}/admin/stores/${s.storeId}/location/approve`, { headers: admin.session, data: {} });
  expect(ok.status()).toBe(200);
  expect(sql(`SELECT pending_location IS NULL FROM stores WHERE id='${s.storeId}'`)).toBe('t');
  expect(sql(`SELECT round(ST_X(location::geometry)::numeric, 2) FROM stores WHERE id='${s.storeId}'`)).toBe('106.83');
});

// store-onboarding-kyc-N01 dan N05
test('N01/N05 radius di luar batas: 400 dan radius lama', async ({ request }) => {
  const admin = await makeAdmin(request, 'OPS_ADMIN');
  const s = await createActiveStore(request, admin);
  for (const radius_m of [199, 25_001, 99_999_999]) {
    const res = await request.put(`${API}/seller/store/radius`, { headers: auth(s.seller), data: { radius_m } });
    await expectError(res, 400, 'VALIDATION_ERROR');
    expect((await res.json()).error.message).toBe('Radius harus antara batas minimum dan maksimum.');
  }
  expect(sql(`SELECT delivery_radius_m FROM stores WHERE id='${s.storeId}'`)).toBe('1500');
});

// store-onboarding-kyc-N02
test('N02 KTP duplikat: 409 ALREADY_EXISTS dan tidak ada toko baru', async ({ request }) => {
  const first = await createStore(request);
  const other = await registerSeller(request);
  const res = await request.post(`${API}/seller/store/onboarding`, {
    headers: { ...auth(other), ...integrity },
    data: await onboardingPayload(request, other, first.nik),
  });
  await expectError(res, 409, 'ALREADY_EXISTS');
  expect(sql(`SELECT count(*) FROM stores WHERE owner_id='${other.user.id}'`)).toBe('0');
});

// store-onboarding-kyc-N03
test('N03 tanpa selfie: ditolak dan tidak ada toko', async ({ request }) => {
  const seller = await registerSeller(request);
  const body: any = await onboardingPayload(request, seller);
  delete body.media.selfie_ktp;
  const res = await request.post(`${API}/seller/store/onboarding`, { headers: { ...auth(seller), ...integrity }, data: body });
  expect(res.status()).toBe(400);
  expect(sql(`SELECT count(*) FROM stores WHERE owner_id='${seller.user.id}'`)).toBe('0');
});

// store-onboarding-kyc-N06
test('N06 tarif bertingkat tidak valid: 400 dan tidak berubah', async ({ request }) => {
  const admin = await makeAdmin(request, 'OPS_ADMIN');
  const s = await createActiveStore(request, admin);
  const res = await request.put(`${API}/seller/store/delivery-fee`, {
    headers: auth(s.seller),
    data: { fee_mode: 'TIERED', fee_tiers: [{ up_to_m: 2000, fee: 5000 }, { up_to_m: 1000, fee: 7000 }] },
  });
  await expectError(res, 400, 'VALIDATION_ERROR');
  expect((await res.json()).error.message).toBe('Tarif ongkir bertingkat tidak valid.');
});

// store-onboarding-kyc-E01
test('E01 draft tersimpan dan dilanjutkan dari langkah terakhir', async ({ request }) => {
  const seller = await registerSeller(request);
  const put = await request.put(`${API}/seller/store/onboarding/draft`, {
    headers: auth(seller),
    data: { step: 3, data: { name: 'Warung Draft' } },
  });
  expect(put.status()).toBe(204);
  const d = await get(await request.get(`${API}/seller/store/onboarding/draft`, { headers: auth(seller) }));
  expect(d.step).toBe(3);
  expect(d.data.name).toBe('Warung Draft');
});

// store-onboarding-kyc-E02
test('E02 jam tumpang tindih: 400 dan jam lama tetap', async ({ request }) => {
  const admin = await makeAdmin(request, 'OPS_ADMIN');
  const s = await createActiveStore(request, admin);
  const put = (hours: unknown) => request.put(`${API}/seller/store/hours`, { headers: auth(s.seller), data: { hours } });
  expect((await put([{ weekday: 0, open_time: '08:00', close_time: '12:00' }])).status()).toBe(200);
  await expectError(
    await put([
      { weekday: 0, open_time: '08:00', close_time: '13:00' },
      { weekday: 0, open_time: '12:00', close_time: '17:00' },
    ]),
    400,
    'VALIDATION_ERROR',
  );
  expect(sql(`SELECT count(*) FROM store_hours WHERE store_id='${s.storeId}'`)).toBe('1');
});

// store-onboarding-kyc-E04
test('E04 staf ke-3 ditolak; daftar tetap 2', async ({ request }) => {
  const admin = await makeAdmin(request, 'OPS_ADMIN');
  const s = await createActiveStore(request, admin);
  const h = auth(s.seller);
  const phones = [uniqueLocalPhone(), uniqueLocalPhone()];
  for (const phone of phones) {
    expect((await request.post(`${API}/seller/store/staff/otp`, { headers: h, data: { phone } })).status()).toBe(200);
    const add = await request.post(`${API}/seller/store/staff`, { headers: h, data: { phone, otp_code: '123456' } });
    expect(add.status(), await add.text()).toBe(201);
  }
  const third = await request.post(`${API}/seller/store/staff/otp`, { headers: h, data: { phone: uniqueLocalPhone() } });
  expect(third.status()).toBe(400);
  expect(sql(`SELECT count(*) FROM store_notify_phones WHERE store_id='${s.storeId}'`)).toBe('2');
});

// store-onboarding-kyc-E05
test('E05 tanpa heartbeat: badge offline; setelah heartbeat tidak offline', async ({ request }) => {
  const admin = await makeAdmin(request, 'OPS_ADMIN');
  const s = await createActiveStore(request, admin);
  const st = () => request.get(`${API}/seller/store`, { headers: auth(s.seller) }).then(get);
  expect((await st()).offline).toBe(true);
  expect((await request.post(`${API}/seller/heartbeat`, { headers: auth(s.seller), data: {} })).status()).toBe(204);
  expect((await st()).offline).toBe(false);
});

// store-onboarding-kyc-M01
test('M01 token pembeli ke onboarding: 403 FORBIDDEN_ROLE, tidak ada toko', async ({ request }) => {
  const buyer = await registerBuyer(request);
  const res = await request.post(`${API}/seller/store/onboarding`, { headers: auth(buyer), data: {} });
  await expectError(res, 403, 'FORBIDDEN_ROLE');
  expect(sql(`SELECT count(*) FROM stores WHERE owner_id='${buyer.user.id}'`)).toBe('0');
});

// store-onboarding-kyc-M02
test('M02 field tidak dikenal ditolak 400', async ({ request }) => {
  const admin = await makeAdmin(request, 'OPS_ADMIN');
  const s = await createActiveStore(request, admin);
  const res = await request.put(`${API}/seller/store/delivery-fee`, {
    headers: auth(s.seller),
    data: { fee_mode: 'FLAT', fee_flat: 5000, delivery_fee: 1 },
  });
  expect(res.status()).toBe(400);
});

// store-onboarding-kyc-M03 (sisi API)
test('M03 SUPPORT_VIEWER tidak bisa menyetujui; status tetap', async ({ request }) => {
  const viewer = await makeAdmin(request, 'SUPPORT_VIEWER');
  const s = await createStore(request);
  const res = await request.post(`${API}/admin/stores/${s.storeId}/approve`, { headers: viewer.session, data: {} });
  await expectError(res, 403, 'FORBIDDEN_ROLE');
  expect(sql(`SELECT status FROM stores WHERE id='${s.storeId}'`)).toBe('PENDING_REVIEW');
});

// store-onboarding-kyc-M04 (sisi API): peran tanpa izin kelola toko melihat toko tanpa data KYC
test('M04 SUPPORT_VIEWER dan MEDIATOR melihat detail toko tanpa ktp_last4 dan dokumen; OPS melihatnya', async ({ request }) => {
  const s = await createStore(request);
  const detail = async (role: 'SUPPORT_VIEWER' | 'DISPUTE_MEDIATOR' | 'OPS_ADMIN') => {
    const a = await makeAdmin(request, role);
    const res = await request.get(`${API}/admin/stores/${s.storeId}`, { headers: a.session });
    expect(res.status(), await res.text()).toBe(200);
    return (await res.json()).data;
  };
  for (const role of ['SUPPORT_VIEWER', 'DISPUTE_MEDIATOR'] as const) {
    const d = await detail(role);
    expect(d.name, role).toBeTruthy();
    expect(d.ktp_last4, role).toBeNull();
    expect(d.documents, role).toEqual([]);
  }
  const ops = await detail('OPS_ADMIN');
  expect(ops.ktp_last4).toMatch(/^\d{4}$/);
  expect(ops.documents.length).toBeGreaterThan(0);
});

// store-onboarding-kyc-N08 (sisi API)
test('N08 tolak tanpa alasan: 400, status tetap', async ({ request }) => {
  const admin = await makeAdmin(request, 'OPS_ADMIN');
  const s = await createStore(request);
  const res = await request.post(`${API}/admin/stores/${s.storeId}/reject`, { headers: admin.session, data: {} });
  expect(res.status()).toBe(400);
  expect((await res.json()).error.message).toBe('Alasan wajib diisi.');
  expect(sql(`SELECT status FROM stores WHERE id='${s.storeId}'`)).toBe('PENDING_REVIEW');
});

// store-onboarding-kyc-C09 (akses dokumen tercatat)
test('C09 admin membuka dokumen KTP: URL <= 60 detik dan audit akses', async ({ request }) => {
  const admin = await makeAdmin(request, 'OPS_ADMIN');
  const s = await createStore(request);
  const res = await request.get(`${API}/admin/stores/${s.storeId}/documents/KTP/url`, { headers: admin.session });
  expect(res.status(), await res.text()).toBe(200);
  expect((await get(res)).expires_in).toBeLessThanOrEqual(60);
  expect(sql(`SELECT count(*) FROM admin_audit_logs WHERE target_id='${s.storeId}' AND action='STORE_KYC_VIEW'`)).toBe('1');
});
