import { test, expect } from '@playwright/test';
import { API, registerBuyer, sha256hex, sql } from '../../support/api';

// auth-rbac-isolation-C03: refresh sekali -> pasangan token baru, refresh lama bertanda used_at.
test('C03 rotasi refresh token', async ({ request }) => {
  const b = await registerBuyer(request);
  const res = await request.post(`${API}/auth/buyer/refresh`, { headers: b.headers, data: { refresh_token: b.refresh_token } });
  expect(res.status(), await res.text()).toBe(200);
  const { data } = await res.json();
  expect(data.access_expires_in).toBe(900);
  expect(data.refresh_token).not.toBe(b.refresh_token);
  expect(data.access_token).not.toBe(b.access_token);
  expect(sql(`SELECT used_at IS NOT NULL FROM refresh_tokens WHERE token_hash='\\x${sha256hex(b.refresh_token)}'`)).toBe('t');
  expect(sql(`SELECT count(DISTINCT family_id) FROM refresh_tokens WHERE user_id='${b.user.id}'`)).toBe('1');
  // token baru bekerja
  const again = await request.post(`${API}/auth/buyer/refresh`, { headers: b.headers, data: { refresh_token: data.refresh_token } });
  expect(again.status()).toBe(200);
});

test('C03 refresh dari perangkat lain atau token asing ditolak', async ({ request }) => {
  const b = await registerBuyer(request);
  const other = { ...b.headers, 'X-Device-Id': 'perangkat-lain' };
  const r1 = await request.post(`${API}/auth/buyer/refresh`, { headers: other, data: { refresh_token: b.refresh_token } });
  expect(r1.status()).toBe(401);
  const r2 = await request.post(`${API}/auth/buyer/refresh`, { headers: b.headers, data: { refresh_token: 'x'.repeat(43) } });
  expect(r2.status()).toBe(401);
  // token masih sah untuk perangkat aslinya
  const ok = await request.post(`${API}/auth/buyer/refresh`, { headers: b.headers, data: { refresh_token: b.refresh_token } });
  expect(ok.status()).toBe(200);
});
