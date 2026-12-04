import { test, expect } from '@playwright/test';
import { API, OTP_TEST_CODE, TEST_PASSWORD, bearer, expectError, registerBuyer, requestRegisterOtp, seedOrder, sql } from '../../support/api';

// auth-rbac-isolation-E07: hapus akun tanpa order aktif -> dianonimkan, status DELETED, nomor bisa daftar lagi.
test('E07 hapus akun menganonimkan data', async ({ request }) => {
  const b = await registerBuyer(request);
  const done = seedOrder(b.user.id, 'COMPLETED'); // order selesai tidak menghalangi, datanya tetap
  sql(`INSERT INTO buyer_addresses (id, user_id, label, recipient_name, recipient_phone, address_text, landmark, location) VALUES (gen_random_uuid(), '${b.user.id}', 'Rumah', 'Budi', '${b.user.phone_e164}', 'Jl. Mawar 5 No 2', 'Pagar hijau', ST_SetSRID(ST_MakePoint(106.81, -6.21), 4326)::geography)`);
  const auth = { ...b.headers, ...bearer(b.access_token) };

  const res = await request.delete(`${API}/me`, { headers: auth });
  expect(res.status(), await res.text()).toBe(204);

  expect(sql(`SELECT status, deleted_at IS NOT NULL, full_name, phone_e164 <> '${b.user.phone_e164}' FROM users WHERE id='${b.user.id}'`)).toBe('DELETED|t|Pengguna Terhapus|t');
  expect(sql(`SELECT recipient_name, recipient_phone <> '${b.user.phone_e164}', address_text, landmark IS NULL, deleted_at IS NOT NULL FROM buyer_addresses WHERE user_id='${b.user.id}'`)).toBe('Dihapus|t|Dihapus|t|t');
  expect(sql(`SELECT count(*) FROM orders WHERE id='${done.orderId}'`)).toBe('1'); // data transaksi tetap
  expect(sql(`SELECT count(*) FROM refresh_tokens WHERE user_id='${b.user.id}' AND revoked_at IS NULL`)).toBe('0');

  await expectError(await request.get(`${API}/me`, { headers: auth }), 401, 'UNAUTHENTICATED');
  const login = await request.post(`${API}/auth/buyer/login`, { headers: b.headers, data: { phone: b.phone, password: TEST_PASSWORD } });
  await expectError(login, 401, 'UNAUTHENTICATED');

  // nomor yang sama dapat mendaftar lagi sebagai akun baru
  sql(`UPDATE otp_requests SET created_at = created_at - interval '2 minutes' WHERE phone_e164='${b.user.phone_e164}'`); // lewati cooldown 60 dtk
  const again = await requestRegisterOtp(request, b.phone);
  expect(again.res.status()).toBe(200);
  const reg = await request.post(`${API}/auth/buyer/register`, {
    headers: again.headers,
    data: { phone: b.phone, otp_code: OTP_TEST_CODE, full_name: 'Pembeli Baru', password: TEST_PASSWORD, accept_tos: true },
  });
  expect(reg.status(), await reg.text()).toBe(201);
  expect((await reg.json()).data.user.id).not.toBe(b.user.id);
});
