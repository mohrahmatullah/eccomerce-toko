import { test, expect } from '@playwright/test';
import {
  API, OTP_TEST_CODE, TEST_PASSWORD, blacklistHash, clientHeaders, expectError, sql, toE164, uniqueLocalPhone,
} from '../../support/api';

// auth-rbac-isolation-N06: nomor di blacklist -> 403 ACCOUNT_BLACKLISTED, tanpa akun.
test('N06 nomor blacklist ditolak saat register', async ({ request }) => {
  const phone = uniqueLocalPhone();
  sql(
    `INSERT INTO blacklists (id, kind, value_hash, reason) VALUES (gen_random_uuid(), 'PHONE', '\\x${blacklistHash('PHONE', toE164(phone))}', 'penipuan')`,
  );
  const res = await request.post(`${API}/auth/buyer/register`, {
    headers: clientHeaders(),
    data: { phone, otp_code: OTP_TEST_CODE, full_name: 'Budi', password: TEST_PASSWORD, accept_tos: true },
  });
  await expectError(res, 403, 'ACCOUNT_BLACKLISTED');
  expect(sql(`SELECT count(*) FROM users WHERE phone_e164='${toE164(phone)}'`)).toBe('0');
});
