import { test, expect } from '@playwright/test';
import { API, bearer, expectError, registerBuyer, sql } from '../../support/api';

// auth-rbac-isolation-N13: nomor belum terverifikasi OTP -> 403 PHONE_NOT_VERIFIED pada guard pembuatan order.
test('N13 guard order menolak nomor belum terverifikasi', async ({ request }) => {
  const b = await registerBuyer(request);
  const auth = { ...b.headers, ...bearer(b.access_token) };
  const guard = () => request.post(`${API}/_test/guard/order`, { headers: auth });

  expect((await guard()).status()).toBe(200); // terverifikasi saat register
  sql(`UPDATE users SET phone_verified_at=NULL WHERE id='${b.user.id}'`);
  await expectError(await guard(), 403, 'PHONE_NOT_VERIFIED', 'Verifikasi nomor WhatsApp terlebih dahulu.');
  expect(sql(`SELECT count(*) FROM orders WHERE buyer_id='${b.user.id}'`)).toBe('0');
});

test('N13 guard tetap mewajibkan autentikasi', async ({ request }) => {
  const b = await registerBuyer(request);
  await expectError(await request.post(`${API}/_test/guard/order`, { headers: b.headers }), 401, 'UNAUTHENTICATED');
});
