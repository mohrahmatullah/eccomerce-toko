import { test, expect } from '@playwright/test';
import { API, bearer, registerSeller, sql } from '../../support/api';

// notifications-worker-N05: endpoint Web Push hanya milik push service resmi (anti-SSRF).
const keys = { p256dh: 'BPkunci-uji-bukan-rahasia', auth: 'auth-uji' };

test('N05 endpoint selain push service resmi ditolak dan tidak tersimpan', async ({ request }) => {
  const seller = await registerSeller(request);
  const headers = { ...seller.headers, ...bearer(seller.access_token) };
  for (const endpoint of [
    'https://169.254.169.254/latest/meta-data',
    'https://localhost/x',
    'https://api:8080/x',
    'https://fcm.googleapis.com.evil.test/x',
    'https://fcm.googleapis.com:8443/x',
    'http://fcm.googleapis.com/fcm/send/abc',
  ]) {
    const res = await request.post(`${API}/seller/web-push/subscribe`, { headers, data: { endpoint, keys } });
    expect(res.status(), endpoint).toBe(400);
    expect((await res.json()).error.code, endpoint).toBe('VALIDATION_ERROR');
  }
  expect(sql(`SELECT count(*) FROM web_push_subscriptions WHERE user_id='${seller.user.id}'`)).toBe('0');
});

test('N05 endpoint FCM resmi diterima', async ({ request }) => {
  const seller = await registerSeller(request);
  const headers = { ...seller.headers, ...bearer(seller.access_token) };
  const res = await request.post(`${API}/seller/web-push/subscribe`, {
    headers,
    data: { endpoint: 'https://fcm.googleapis.com/fcm/send/abc123', keys },
  });
  expect(res.status(), await res.text()).toBe(204);
});
