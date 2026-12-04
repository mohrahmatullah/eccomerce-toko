import { test, expect } from '@playwright/test';
import { API, OTP_TEST_CODE, TEST_PASSWORD, bearer, expectError, registerBuyer, sql } from '../../support/api';

// auth-rbac-isolation-C08: reset password via OTP -> password berubah, semua sesi dicabut.
test('C08 reset password pembeli', async ({ request }) => {
  const b = await registerBuyer(request);
  const otp = await request.post(`${API}/auth/buyer/otp/request`, { headers: b.headers, data: { phone: b.phone, purpose: 'RESET_PASSWORD' } });
  expect(otp.status(), await otp.text()).toBe(200);
  const newPassword = 'Baru-Pass-2027!';
  const res = await request.post(`${API}/auth/buyer/password/reset`, {
    headers: b.headers,
    data: { phone: b.phone, otp_code: OTP_TEST_CODE, new_password: newPassword },
  });
  expect(res.status(), await res.text()).toBe(204);

  const old = await request.post(`${API}/auth/buyer/login`, { headers: b.headers, data: { phone: b.phone, password: TEST_PASSWORD } });
  await expectError(old, 401, 'UNAUTHENTICATED');
  const fresh = await request.post(`${API}/auth/buyer/login`, { headers: b.headers, data: { phone: b.phone, password: newPassword } });
  expect(fresh.status(), await fresh.text()).toBe(200);

  // sesi lama mati: refresh dan access
  const refresh = await request.post(`${API}/auth/buyer/refresh`, { headers: b.headers, data: { refresh_token: b.refresh_token } });
  expect(refresh.status()).toBe(401);
  const me = await request.get(`${API}/me`, { headers: { ...b.headers, ...bearer(b.access_token) } });
  expect(me.status()).toBe(401);
  // sesi baru (setelah reset) hidup
  const newMe = await request.get(`${API}/me`, { headers: { ...b.headers, ...bearer((await fresh.json()).data.access_token) } });
  expect(newMe.status()).toBe(200);
  expect(sql(`SELECT failed_login_count FROM users WHERE id='${b.user.id}'`)).toBe('0');
});

test('C08 reset: OTP salah dan password lemah ditolak tanpa perubahan', async ({ request }) => {
  const b = await registerBuyer(request);
  await request.post(`${API}/auth/buyer/otp/request`, { headers: b.headers, data: { phone: b.phone, purpose: 'RESET_PASSWORD' } });
  const weak = await request.post(`${API}/auth/buyer/password/reset`, {
    headers: b.headers, data: { phone: b.phone, otp_code: OTP_TEST_CODE, new_password: 'password' },
  });
  await expectError(weak, 400, 'VALIDATION_ERROR');
  const wrong = await request.post(`${API}/auth/buyer/password/reset`, {
    headers: b.headers, data: { phone: b.phone, otp_code: '000000', new_password: 'Baru-Pass-2027!' },
  });
  await expectError(wrong, 422, 'OTP_INVALID');
  const still = await request.post(`${API}/auth/buyer/login`, { headers: b.headers, data: { phone: b.phone, password: TEST_PASSWORD } });
  expect(still.status()).toBe(200);
});

test('C08 nomor tak terdaftar: OTP diminta sukses seragam, reset ditolak OTP_INVALID', async ({ request }) => {
  const b = await registerBuyer(request);
  const req = await request.post(`${API}/auth/buyer/otp/request`, { headers: b.headers, data: { phone: '081311112222', purpose: 'RESET_PASSWORD' } });
  expect(req.status()).toBe(200);
  const res = await request.post(`${API}/auth/buyer/password/reset`, {
    headers: b.headers, data: { phone: '081311112222', otp_code: OTP_TEST_CODE, new_password: 'Baru-Pass-2027!' },
  });
  await expectError(res, 422, 'OTP_INVALID');
});
