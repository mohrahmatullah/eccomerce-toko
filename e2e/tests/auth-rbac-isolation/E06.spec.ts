import { test, expect } from '@playwright/test';
import { API, OTP_TEST_CODE, TEST_PASSWORD, requestRegisterOtp, sql, toE164, uniqueLocalPhone } from '../../support/api';

// auth-rbac-isolation-E06: 08… dan +62… dinormalisasi menjadi satu phone_e164.
test('E06 OTP diminta dengan 08…, register dengan +62… -> satu akun ternormalisasi', async ({ request }) => {
  const local = uniqueLocalPhone();
  const { headers } = await requestRegisterOtp(request, local);
  const res = await request.post(`${API}/auth/buyer/register`, {
    headers,
    data: { phone: toE164(local), otp_code: OTP_TEST_CODE, full_name: 'Siti', password: TEST_PASSWORD, accept_tos: true },
  });
  expect(res.status(), await res.text()).toBe(201);
  expect((await res.json()).data.user.phone_e164).toBe(toE164(local));
  expect(sql(`SELECT count(*) FROM users WHERE phone_e164='${toE164(local)}'`)).toBe('1');
});

test('E06 format 62… dan spasi/strip diterima; format salah ditolak', async ({ request }) => {
  const local = uniqueLocalPhone();
  const messy = `62 ${local.slice(1, 5)}-${local.slice(5)}`;
  const { headers } = await requestRegisterOtp(request, messy);
  const ok = await request.post(`${API}/auth/buyer/register`, {
    headers,
    data: { phone: messy, otp_code: OTP_TEST_CODE, full_name: 'Siti', password: TEST_PASSWORD, accept_tos: true },
  });
  expect(ok.status(), await ok.text()).toBe(201);
  expect((await ok.json()).data.user.phone_e164).toBe(toE164(local));

  const bad = await request.post(`${API}/auth/buyer/register`, {
    headers,
    data: { phone: '12345', otp_code: OTP_TEST_CODE, full_name: 'Siti', password: TEST_PASSWORD, accept_tos: true },
  });
  expect(bad.status()).toBe(400);
  expect((await bad.json()).error.details[0].field).toBe('phone');
});
