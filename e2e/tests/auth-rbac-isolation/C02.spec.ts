import { test, expect } from '@playwright/test';
import { API, TEST_PASSWORD, registerBuyer, sql } from '../../support/api';

// auth-rbac-isolation-C02: login benar dari perangkat dikenal -> access 900 dtk, refresh terikat device.
test('C02 login pembeli dari perangkat yang dikenal', async ({ request }) => {
  const b = await registerBuyer(request);
  const res = await request.post(`${API}/auth/buyer/login`, {
    headers: b.headers,
    data: { phone: b.phone, password: TEST_PASSWORD },
  });
  expect(res.status(), await res.text()).toBe(200);
  const { data } = await res.json();
  expect(data.access_expires_in).toBe(900);
  expect(data.user.role).toBe('BUYER');
  expect(data.refresh_token).not.toBe(b.refresh_token);
  expect(
    sql(`SELECT count(*) FROM refresh_tokens r JOIN devices d ON d.id=r.device_id WHERE r.user_id='${b.user.id}' AND d.user_id=r.user_id`),
  ).toBe('2');
  expect(sql(`SELECT last_login_at IS NOT NULL, failed_login_count FROM users WHERE id='${b.user.id}'`)).toBe('t|0');
});

test('C02 password salah / nomor tidak dikenal -> pesan sama, tanpa token', async ({ request }) => {
  const b = await registerBuyer(request);
  const wrong = await request.post(`${API}/auth/buyer/login`, { headers: b.headers, data: { phone: b.phone, password: 'Salah-Besar-1!' } });
  const unknown = await request.post(`${API}/auth/buyer/login`, { headers: b.headers, data: { phone: '081200000000', password: 'Salah-Besar-1!' } });
  expect(wrong.status()).toBe(401);
  expect(unknown.status()).toBe(401);
  const [a, c] = [await wrong.json(), await unknown.json()];
  expect(a.error.code).toBe('UNAUTHENTICATED');
  expect(a.error.message).toBe(c.error.message);
  expect(a.error.message).toBe('Nomor atau password salah.');
  expect(a.data).toBeUndefined();
});
