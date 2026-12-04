import { test, expect } from '@playwright/test';
import { API, OTP_TEST_CODE, TEST_PASSWORD, clientHeaders, expectError, registerBuyer, requestRegisterOtp, sql, toE164, uniqueLocalPhone } from '../../support/api';

// auth-rbac-isolation-N12: akun pembeli ke-4 dari satu perangkat -> 403 DEVICE_ACCOUNT_LIMIT, akun tidak dibuat.
test('N12 batas 3 akun per perangkat', async ({ request }) => {
  const headers = clientHeaders();
  for (let i = 0; i < 3; i++) await registerBuyer(request, { headers });

  const phone = uniqueLocalPhone();
  await requestRegisterOtp(request, phone, headers);
  const res = await request.post(`${API}/auth/buyer/register`, {
    headers,
    data: { phone, otp_code: OTP_TEST_CODE, full_name: 'Akun Keempat', password: TEST_PASSWORD, accept_tos: true },
  });
  await expectError(res, 403, 'DEVICE_ACCOUNT_LIMIT', 'Perangkat ini sudah dipakai oleh 3 akun.');
  expect(sql(`SELECT count(*) FROM users WHERE phone_e164='${toE164(phone)}'`)).toBe('0');
  // OTP tidak terbakar oleh penolakan ini
  expect(sql(`SELECT attempts FROM otp_requests WHERE phone_e164='${toE164(phone)}' ORDER BY created_at DESC LIMIT 1`)).toBe('0');

  // perangkat lain tidak terpengaruh
  const other = await registerBuyer(request);
  expect(other.user.role).toBe('BUYER');
});

test('N12 akun yang dihapus tidak dihitung', async ({ request }) => {
  const headers = clientHeaders();
  const a = await registerBuyer(request, { headers });
  await registerBuyer(request, { headers });
  await registerBuyer(request, { headers });
  const del = await request.delete(`${API}/me`, { headers: { ...a.headers, Authorization: `Bearer ${a.access_token}` } });
  expect(del.status()).toBe(204);
  const fourth = await registerBuyer(request, { headers });
  expect(fourth.user.status).toBe('ACTIVE');
});
