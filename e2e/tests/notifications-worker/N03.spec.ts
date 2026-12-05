import { test, expect } from '@playwright/test';
import { API, bearer, expectError, registerSeller, sql } from '../../support/api';

// notifications-worker-N03: token FCM kosong ditolak; token sah tersimpan.
test('N03 token FCM penjual', async ({ request }) => {
  const s = await registerSeller(request);
  const h = { ...s.headers, ...bearer(s.access_token) };
  const bad = await request.put(`${API}/seller/devices/fcm`, { headers: h, data: { fcm_token: '' } });
  await expectError(bad, 400, 'VALIDATION_ERROR', 'Token FCM tidak valid.');
  const ok = await request.put(`${API}/seller/devices/fcm`, { headers: h, data: { fcm_token: `tok-${s.user.id}` } });
  expect(ok.status()).toBe(204);
  expect(sql(`SELECT fcm_token FROM devices WHERE user_id='${s.user.id}'`)).toBe(`tok-${s.user.id}`);
});
