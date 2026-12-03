import { test } from '@playwright/test';
import { API, clientHeaders, expectError } from '../../support/api';

// platform-foundation-N05: X-App-Version di bawah min_app_version.<app> -> 426, tanpa efek.
test('N05 versi 0.9.0 ke rute buyer -> APP_UPGRADE_REQUIRED', async ({ request }) => {
  const res = await request.get(`${API}/buyer/cart`, { headers: clientHeaders({ version: '0.9.0' }) });
  await expectError(res, 426, 'APP_UPGRADE_REQUIRED', 'Versi aplikasi terlalu lama. Silakan perbarui.');
});

test('N05 versi tidak ada dianggap terlalu lama', async ({ request }) => {
  const h = clientHeaders();
  delete h['X-App-Version'];
  await expectError(await request.get(`${API}/buyer/cart`, { headers: h }), 426, 'APP_UPGRADE_REQUIRED');
});

test('N05 versi minimum persis lolos pemeriksaan versi (lalu 401 karena belum login)', async ({ request }) => {
  const res = await request.get(`${API}/buyer/cart`, { headers: clientHeaders({ version: '1.0.0' }) });
  await expectError(res, 401, 'UNAUTHENTICATED');
});
