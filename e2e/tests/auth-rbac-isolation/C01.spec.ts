import { test, expect } from '@playwright/test';
import {
  API, OTP_TEST_CODE, TEST_PASSWORD, clientHeaders, requestRegisterOtp, sql, toE164, uniqueLocalPhone,
} from '../../support/api';

// auth-rbac-isolation-C01: OTP lalu register -> akun ACTIVE, ToS tersimpan, token diterbitkan.
test('C01 register pembeli dengan OTP', async ({ request }) => {
  const phone = uniqueLocalPhone();
  const { res: otp, headers } = await requestRegisterOtp(request, phone);
  expect(otp.status(), await otp.text()).toBe(200);

  const res = await request.post(`${API}/auth/buyer/register`, {
    headers,
    data: { phone, otp_code: OTP_TEST_CODE, full_name: 'Budi Santoso', password: TEST_PASSWORD, accept_tos: true },
  });
  expect(res.status(), await res.text()).toBe(201);
  const { data } = await res.json();
  expect(data.access_expires_in).toBe(900);
  expect(data.access_token.split('.')).toHaveLength(3);
  expect(data.refresh_token.length).toBeGreaterThanOrEqual(43);
  expect(data.user).toMatchObject({ role: 'BUYER', status: 'ACTIVE', phone_e164: toE164(phone), full_name: 'Budi Santoso' });

  const row = sql(
    `SELECT status, tos_version IS NOT NULL, tos_accepted_at IS NOT NULL, phone_verified_at IS NOT NULL FROM users WHERE phone_e164='${toE164(phone)}' AND role='BUYER'`,
  );
  expect(row).toBe('ACTIVE|t|t|t');
  expect(sql(`SELECT count(*) FROM buyer_profiles bp JOIN users u ON u.id=bp.user_id WHERE u.phone_e164='${toE164(phone)}'`)).toBe('1');
  expect(sql(`SELECT count(*) FROM refresh_tokens r JOIN users u ON u.id=r.user_id WHERE u.phone_e164='${toE164(phone)}' AND r.audience='daridanke-buyer'`)).toBe('1');
});

test('C01 ToS wajib disetujui', async ({ request }) => {
  const phone = uniqueLocalPhone();
  const { headers } = await requestRegisterOtp(request, phone);
  const res = await request.post(`${API}/auth/buyer/register`, {
    headers,
    data: { phone, otp_code: OTP_TEST_CODE, full_name: 'Budi Santoso', password: TEST_PASSWORD, accept_tos: false },
  });
  expect(res.status()).toBe(400);
  expect((await res.json()).error.details[0].field).toBe('accept_tos');
  expect(sql(`SELECT count(*) FROM users WHERE phone_e164='${toE164(phone)}'`)).toBe('0');
});
