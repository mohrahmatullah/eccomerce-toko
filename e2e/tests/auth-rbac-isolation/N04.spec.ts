import { test, expect } from '@playwright/test';
import {
  API, TEST_PASSWORD, bearer, clientHeaders, expectError, jwtClaims, registerBuyer, registerSeller, sql,
} from '../../support/api';

// auth-rbac-isolation-N04: kredensial role lain di endpoint login yang salah -> 403 ROLE_MISMATCH, tanpa token.
test('N04 akun pembeli login ke /auth/seller/login', async ({ request }) => {
  const b = await registerBuyer(request);
  const res = await request.post(`${API}/auth/seller/login`, {
    headers: clientHeaders({ app: 'com.daridanke.seller' }),
    data: { phone: b.phone, password: TEST_PASSWORD },
  });
  const body = await expectError(res, 403, 'ROLE_MISMATCH', 'Akun ini bukan akun penjual.');
  expect((body as unknown as { data?: unknown }).data).toBeUndefined();
  expect(sql(`SELECT count(*) FROM refresh_tokens WHERE user_id='${b.user.id}'`)).toBe('1'); // hanya dari register
});

test('N04 akun penjual login ke /auth/buyer/login', async ({ request }) => {
  const s = await registerSeller(request);
  const res = await request.post(`${API}/auth/buyer/login`, {
    headers: clientHeaders({ app: 'com.daridanke.buyer' }),
    data: { phone: s.phone, password: TEST_PASSWORD },
  });
  await expectError(res, 403, 'ROLE_MISMATCH', 'Akun ini bukan akun pembeli.');
});

test('N04 password salah tidak membuka informasi role', async ({ request }) => {
  const b = await registerBuyer(request);
  const res = await request.post(`${API}/auth/seller/login`, {
    headers: clientHeaders({ app: 'com.daridanke.seller' }),
    data: { phone: b.phone, password: 'Salah-Besar-1!' },
  });
  await expectError(res, 401, 'UNAUTHENTICATED', 'Nomor atau password salah.');
});

test('N04 pasangan audience: APK dan web penjual, aplikasi lain ditolak', async ({ request }) => {
  const apk = await registerSeller(request, 'com.daridanke.seller');
  expect(jwtClaims(apk.access_token)).toMatchObject({ role: 'SELLER', aud: 'daridanke-seller', app_pkg: 'com.daridanke.seller' });

  const web = await registerSeller(request, 'web-seller');
  expect(jwtClaims(web.access_token)).toMatchObject({ role: 'SELLER', aud: 'daridanke-seller-web', app_pkg: 'web-seller' });
  expect((await request.get(`${API}/me`, { headers: { ...web.headers, ...bearer(web.access_token) } })).status()).toBe(200);

  // seller mendaftar/login lewat header aplikasi pembeli -> AUDIENCE_MISMATCH
  const wrongApp = await request.post(`${API}/auth/seller/login`, {
    headers: clientHeaders({ app: 'com.daridanke.buyer' }),
    data: { phone: apk.phone, password: TEST_PASSWORD },
  });
  await expectError(wrongApp, 403, 'AUDIENCE_MISMATCH');
  const adminApp = await request.post(`${API}/auth/seller/login`, {
    headers: clientHeaders({ app: 'web-admin' }),
    data: { phone: apk.phone, password: TEST_PASSWORD },
  });
  await expectError(adminApp, 403, 'AUDIENCE_MISMATCH');

  // token penjual tidak bisa logout lewat grup pembeli
  const out = await request.post(`${API}/auth/buyer/logout`, { headers: { ...apk.headers, ...bearer(apk.access_token) } });
  await expectError(out, 403, 'AUDIENCE_MISMATCH');
  // dan sebaliknya: logout seller sah
  const ok = await request.post(`${API}/auth/seller/logout`, { headers: { ...apk.headers, ...bearer(apk.access_token) } });
  expect(ok.status()).toBe(204);
});

test('N04 satu nomor boleh punya akun buyer dan seller terpisah (E03)', async ({ request }) => {
  const s = await registerSeller(request);
  // cooldown OTP berlaku per nomor tujuan (anti-spam WhatsApp), jadi lewati 60 dtk setelah OTP register penjual
  sql(`UPDATE otp_requests SET created_at = created_at - interval '2 minutes' WHERE phone_e164='${s.user.phone_e164}'`);
  const headers = clientHeaders({ app: 'com.daridanke.buyer' });
  const otp = await request.post(`${API}/auth/buyer/otp/request`, { headers, data: { phone: s.phone, purpose: 'REGISTER' } });
  expect(otp.status()).toBe(200);
  const reg = await request.post(`${API}/auth/buyer/register`, {
    headers,
    data: { phone: s.phone, otp_code: '123456', full_name: 'Pembeli Sama Nomor', password: TEST_PASSWORD, accept_tos: true },
  });
  expect(reg.status(), await reg.text()).toBe(201);
  expect(sql(`SELECT count(*) FROM users WHERE phone_e164='${s.user.phone_e164}'`)).toBe('2');
});
