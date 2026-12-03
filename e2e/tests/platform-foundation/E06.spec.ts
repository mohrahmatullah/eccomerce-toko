import { test, expect } from '@playwright/test';
import { API, clientHeaders, expectError } from '../../support/api';

// platform-foundation-E06: query statistik gagal -> /public/stats 503 (envelope), /public/config tetap 200.
// Fault injection lewat rute uji (hanya aktif saat ENABLE_TEST_ROUTES).
test('E06 stats gagal tidak memecah config', async ({ request }) => {
  await request.post(`${API}/_test/faults`, { headers: clientHeaders(), data: { stats_fail: true } });
  try {
    const stats = await request.get(`${API}/public/stats`, { headers: clientHeaders() });
    await expectError(stats, 503, 'SERVICE_UNAVAILABLE', 'Layanan sementara tidak tersedia.');
    expect((await request.get(`${API}/public/config`, { headers: clientHeaders() })).status()).toBe(200);
  } finally {
    await request.post(`${API}/_test/faults`, { headers: clientHeaders(), data: { stats_fail: false } });
  }
  expect((await request.get(`${API}/public/stats`, { headers: clientHeaders() })).status()).toBe(200);
});
