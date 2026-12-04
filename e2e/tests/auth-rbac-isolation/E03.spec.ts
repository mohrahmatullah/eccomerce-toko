import { test, expect } from '@playwright/test';
import { API, OTP_TEST_CODE, TEST_PASSWORD, clientHeaders, registerSeller, sql } from '../../support/api';

// auth-rbac-isolation-E03: nomor milik SELLER dapat mendaftar sebagai pembeli -> dua akun terpisah.
test('E03 nomor penjual mendaftar sebagai pembeli', async ({ request }) => {
  const s = await registerSeller(request);
  sql(`UPDATE otp_requests SET created_at = created_at - interval '2 minutes' WHERE phone_e164='${s.user.phone_e164}'`); // lewati cooldown nomor
  const headers = clientHeaders({ app: 'com.daridanke.buyer' });
  const otp = await request.post(`${API}/auth/buyer/otp/request`, { headers, data: { phone: s.phone, purpose: 'REGISTER' } });
  expect(otp.status()).toBe(200);
  const reg = await request.post(`${API}/auth/buyer/register`, {
    headers,
    data: { phone: s.phone, otp_code: OTP_TEST_CODE, full_name: 'Pembeli Sama Nomor', password: TEST_PASSWORD, accept_tos: true },
  });
  expect(reg.status(), await reg.text()).toBe(201);
  const b = (await reg.json()).data.user;
  expect(b.id).not.toBe(s.user.id);
  expect(sql(`SELECT string_agg(role::text, ',' ORDER BY role) FROM users WHERE phone_e164='${s.user.phone_e164}'`)).toBe('BUYER,SELLER');
  // masing-masing login ke endpoint role-nya sendiri
  const sl = await request.post(`${API}/auth/seller/login`, { headers: s.headers, data: { phone: s.phone, password: TEST_PASSWORD } });
  expect(sl.status()).toBe(200);
});
