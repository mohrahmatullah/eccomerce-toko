import { test, expect } from '@playwright/test';
import { API, bearer, cli, clientHeaders, expectError, registerBuyer, setSetting, sql, uniqueLocalPhone } from '../../support/api';
import { composeRedis } from '../../support/gps';
import { auth } from '../../support/stores';
import { centre, here, storeAt } from '../../support/discovery';

// Berjalan SERIAL (project api-global): mengubah setting global auth_min_iat dan mematikan Redis.

// hardening-release-C15
test('C15 sessions:revoke-all: refresh tercabut, access token lama 401 TOKEN_EXPIRED, login baru berfungsi', async ({ request }) => {
  const a = await registerBuyer(request);
  const b = await registerBuyer(request);
  const me = (r: typeof a) => request.get(`${API}/me`, { headers: { ...r.headers, ...bearer(r.access_token) } });
  expect((await me(a)).status()).toBe(200);
  try {
    await new Promise((r) => setTimeout(r, 1500)); // iat memakai detik; token harus terbit sebelum batas
    const out = cli(['sessions:revoke-all']);
    expect(out).toMatch(/\d+/);
    expect(sql(`SELECT count(*) FROM refresh_tokens WHERE user_id IN ('${a.user.id}','${b.user.id}') AND revoked_at IS NULL`)).toBe('0');
    for (const r of [a, b]) {
      const res = await me(r);
      await expectError(res, 401, 'TOKEN_EXPIRED') // A91: pesan terkirim "Sesi telah berakhir. Silakan masuk kembali.";
    }
    const refresh = await request.post(`${API}/auth/buyer/refresh`, { headers: a.headers, data: { refresh_token: a.refresh_token } });
    expect(refresh.status()).toBe(401);
    // sesi baru sesudah batas diterima
    await new Promise((r) => setTimeout(r, 1100));
    const login = await request.post(`${API}/auth/buyer/login`, { headers: a.headers, data: { phone: a.phone, password: 'Uji-Pass-2026!' } });
    expect(login.status(), await login.text()).toBe(200);
    const fresh = (await login.json()).data.access_token as string;
    expect((await request.get(`${API}/me`, { headers: { ...a.headers, ...bearer(fresh) } })).status()).toBe(200);
  } finally {
    setSetting('auth_min_iat', 0); // jangan mengganggu tes lain
  }
});

// hardening-release-E08
test('E08 Redis mati: discovery tetap dari DB, OTP fail-closed 429 RATE_LIMITED', async ({ request }) => {
  const c = centre();
  const id = storeAt(c, 500);
  const buyer = await registerBuyer(request);
  const url = `${API}/buyer/discover/stores?${here(c, '&radius_m=3000')}`;
  const before = await request.get(url, { headers: auth(buyer) });
  expect(before.status(), await before.text()).toBe(200);
  composeRedis('stop');
  try {
    const disc = await request.get(url, { headers: auth(buyer) });
    expect(disc.status(), await disc.text()).toBe(200);
    expect((await disc.json()).data.map((s: { id: string }) => s.id)).toContain(id);
    const otp = await request.post(`${API}/auth/buyer/otp/request`, {
      headers: clientHeaders(),
      data: { phone: uniqueLocalPhone(), purpose: 'REGISTER' },
    });
    await expectError(otp, 429, 'RATE_LIMITED', 'Terlalu banyak permintaan. Coba lagi nanti.');
  } finally {
    composeRedis('start');
    await expect.poll(async () => (await request.get('/readyz')).status(), { timeout: 30_000 }).toBe(200);
  }
});
