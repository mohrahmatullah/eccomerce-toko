import { test, expect } from '@playwright/test';
import { API, OTP_TEST_CODE, expectError, requestRegisterOtp, sql, toE164, uniqueLocalPhone } from '../../support/api';

// auth-rbac-isolation-N09: password umum/lemah -> 400 VALIDATION_ERROR pada field password, tanpa akun.
for (const [label, password] of [['umum', 'password'], ['pendek', 'Ab1!'], ['kosong', '']] as const) {
  test(`N09 password ${label} ditolak`, async ({ request }) => {
    const phone = uniqueLocalPhone();
    const { headers } = await requestRegisterOtp(request, phone);
    const res = await request.post(`${API}/auth/buyer/register`, {
      headers,
      data: { phone, otp_code: OTP_TEST_CODE, full_name: 'Budi', password, accept_tos: true },
    });
    const body = await expectError(res, 400, 'VALIDATION_ERROR');
    expect(body.error.details?.map((d) => d.field)).toContain('password');
    expect(sql(`SELECT count(*) FROM users WHERE phone_e164='${toE164(phone)}'`)).toBe('0');
  });
}
