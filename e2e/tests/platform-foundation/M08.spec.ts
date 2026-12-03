import { test, expect } from '@playwright/test';
import { API, clientHeaders, expectError } from '../../support/api';

// platform-foundation-M08: rute grup terproteksi tanpa token -> 401 UNAUTHENTICATED, tanpa data bocor.
for (const [app, path] of [
  ['com.daridanke.buyer', '/buyer/cart'],
  ['com.daridanke.seller', '/seller/orders'],
  ['web-admin', '/admin/users'],
] as const) {
  test(`M08 ${path} tanpa token`, async ({ request }) => {
    const res = await request.get(`${API}${path}`, { headers: clientHeaders({ app }) });
    const body = await expectError(res, 401, 'UNAUTHENTICATED', 'Autentikasi diperlukan.');
    expect(JSON.stringify(body)).not.toMatch(/"data"/);
  });
}
