import { test, expect } from '@playwright/test';
import {
  API, OTP_TEST_CODE, TEST_PASSWORD, bearer, expectError, loginNewDevice, registerBuyer, sql, toE164, uniqueLocalPhone,
} from '../../support/api';

// auth-rbac-isolation-C13: ganti nomor dengan dua OTP -> nomor baru, sesi lain dicabut.
test('C13 ganti nomor WhatsApp', async ({ request }) => {
  const b = await registerBuyer(request);
  const other = await loginNewDevice(request, b.phone);
  const auth = { ...b.headers, ...bearer(b.access_token) };
  const newPhone = uniqueLocalPhone();

  const otp = await request.post(`${API}/me/phone/otp`, { headers: auth, data: { new_phone: newPhone } });
  expect(otp.status(), await otp.text()).toBe(200);
  // OTP terkirim ke KEDUA nomor (nomor lama juga menerima OTP register dan login perangkat baru)
  expect(sql(`SELECT count(*) FROM notification_outbox WHERE to_address='${toE164(newPhone)}'`)).toBe('1');
  expect(sql(`SELECT count(*) FROM notification_outbox WHERE to_address='${b.user.phone_e164}'`)).toBe('3');

  const wrong = await request.put(`${API}/me/phone`, {
    headers: auth, data: { new_phone: newPhone, old_otp_code: '000000', new_otp_code: OTP_TEST_CODE },
  });
  await expectError(wrong, 422, 'OTP_INVALID');

  const res = await request.put(`${API}/me/phone`, {
    headers: auth, data: { new_phone: newPhone, old_otp_code: OTP_TEST_CODE, new_otp_code: OTP_TEST_CODE },
  });
  expect(res.status(), await res.text()).toBe(200);
  expect((await res.json()).data.phone_e164).toBe(toE164(newPhone));
  expect(sql(`SELECT phone_e164 FROM users WHERE id='${b.user.id}'`)).toBe(toE164(newPhone));

  // sesi ini tetap hidup, sesi lain dicabut
  expect((await request.get(`${API}/me`, { headers: auth })).status()).toBe(200);
  const otherRefresh = await request.post(`${API}/auth/buyer/refresh`, { headers: other.headers, data: { refresh_token: other.refresh_token } });
  expect(otherRefresh.status()).toBe(401);
  expect((await request.get(`${API}/me`, { headers: { ...other.headers, ...bearer(other.access_token) } })).status()).toBe(401);

  // login dengan nomor baru berhasil, nomor lama tidak
  const login = await request.post(`${API}/auth/buyer/login`, { headers: b.headers, data: { phone: newPhone, password: TEST_PASSWORD } });
  expect(login.status()).toBe(200);
  const oldLogin = await request.post(`${API}/auth/buyer/login`, { headers: b.headers, data: { phone: b.phone, password: TEST_PASSWORD } });
  expect(oldLogin.status()).toBe(401);
});

test('C13 nomor baru yang sudah dipakai tidak bisa dipakai', async ({ request }) => {
  const a = await registerBuyer(request);
  const taken = await registerBuyer(request);
  const auth = { ...a.headers, ...bearer(a.access_token) };
  await request.post(`${API}/me/phone/otp`, { headers: auth, data: { new_phone: taken.phone } });
  const res = await request.put(`${API}/me/phone`, {
    headers: auth, data: { new_phone: taken.phone, old_otp_code: OTP_TEST_CODE, new_otp_code: OTP_TEST_CODE },
  });
  // OTP ke nomor terpakai tidak pernah dikirim -> tidak bisa lolos verifikasi
  await expectError(res, 422, 'OTP_INVALID');
  expect(sql(`SELECT phone_e164 FROM users WHERE id='${a.user.id}'`)).toBe(a.user.phone_e164);
});
