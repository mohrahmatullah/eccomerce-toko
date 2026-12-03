import { test, expect } from '@playwright/test';
import { API, clientHeaders, expectError, setSetting } from '../../support/api';

// platform-foundation-E05: maintenance_mode=true -> 503 MAINTENANCE + Retry-After; /healthz, /readyz, /public/config tetap.
// Berjalan SERIAL (mengubah setting global).
test.afterEach(() => setSetting('maintenance_mode', false));

test('E05 mode pemeliharaan', async ({ request }) => {
  setSetting('maintenance_mode', true);
  await expect
    .poll(async () => (await request.get(`${API}/_test/items`, { headers: clientHeaders() })).status(), { timeout: 3000 })
    .toBe(503);

  const biz = await request.get(`${API}/buyer/cart`, { headers: clientHeaders() });
  await expectError(biz, 503, 'MAINTENANCE', 'Sistem sedang dalam pemeliharaan.');
  expect(Number(biz.headers()['retry-after'])).toBeGreaterThan(0);

  for (const p of ['/healthz', '/readyz', `${API}/public/config`]) {
    expect((await request.get(p, { headers: clientHeaders() })).status(), p).toBe(200);
  }
  const cfg = await (await request.get(`${API}/public/config`)).json();
  expect(cfg.data.maintenance_mode).toBe(true);
});

test('E05 pulih setelah dimatikan', async ({ request }) => {
  setSetting('maintenance_mode', false);
  await expect
    .poll(async () => (await request.get(`${API}/_test/items`, { headers: clientHeaders() })).status(), { timeout: 3000 })
    .toBe(200);
});
