import { test, expect } from '@playwright/test';
import { API, OTP_TEST_CODE, TEST_PASSWORD, clientHeaders, expectError, registerBuyer, sql } from '../../support/api';

// auth-rbac-isolation-E04: perangkat baru -> minta OTP, token hanya setelah OTP benar.
test('E04 login dari perangkat baru meminta OTP', async ({ request }) => {
  const b = await registerBuyer(request);
  const fresh = clientHeaders({ ip: b.headers['X-Forwarded-For'] });
  const before = sql(`SELECT count(*) FROM devices WHERE user_id='${b.user.id}'`);

  const first = await request.post(`${API}/auth/buyer/login`, { headers: fresh, data: { phone: b.phone, password: TEST_PASSWORD } });
  expect(first.status(), await first.text()).toBe(202);
  const challenge = (await first.json()).data;
  expect(challenge.otp_required).toBe(true);
  expect(challenge.access_token).toBeUndefined();
  expect(sql(`SELECT count(*) FROM devices WHERE user_id='${b.user.id}'`)).toBe(before); // belum ada perangkat baru

  const wrong = await request.post(`${API}/auth/buyer/login`, {
    headers: fresh, data: { phone: b.phone, password: TEST_PASSWORD, otp_code: '000000' },
  });
  await expectError(wrong, 422, 'OTP_INVALID', 'Kode OTP salah.');

  const ok = await request.post(`${API}/auth/buyer/login`, {
    headers: fresh, data: { phone: b.phone, password: TEST_PASSWORD, otp_code: OTP_TEST_CODE },
  });
  expect(ok.status(), await ok.text()).toBe(200);
  expect((await ok.json()).data.access_token.split('.')).toHaveLength(3);
  expect(Number(sql(`SELECT count(*) FROM devices WHERE user_id='${b.user.id}'`))).toBe(Number(before) + 1);

  // perangkat itu kini dikenal: tidak perlu OTP lagi
  const again = await request.post(`${API}/auth/buyer/login`, { headers: fresh, data: { phone: b.phone, password: TEST_PASSWORD } });
  expect(again.status()).toBe(200);
});

test('E04 password salah di perangkat baru tidak mengirim OTP', async ({ request }) => {
  const b = await registerBuyer(request);
  const fresh = clientHeaders();
  const res = await request.post(`${API}/auth/buyer/login`, { headers: fresh, data: { phone: b.phone, password: 'Salah-Besar-1!' } });
  await expectError(res, 401, 'UNAUTHENTICATED');
  expect(sql(`SELECT count(*) FROM otp_requests WHERE phone_e164='${b.user.phone_e164}' AND purpose='LOGIN_NEW_DEVICE'`)).toBe('0');
});
