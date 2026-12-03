import { test, expect } from '@playwright/test';
import { API, clientHeaders, expectError } from '../../support/api';

// platform-foundation-M10: pembuatan admin hanya lewat CLI; tidak ada rute HTTP admin:create.
for (const path of ['/admin:create', `${API}/admin:create`, `${API}/admin/create`, `${API}/admin/admin:create`]) {
  test(`M10 POST ${path} tidak ada`, async ({ request }) => {
    const res = await request.post(path, { headers: clientHeaders(), data: { email: 'x@example.test', password: 'kata-sandi-1' } });
    expect([401, 404]).toContain(res.status());
    if (res.status() === 404) await expectError(res, 404, 'NOT_FOUND');
  });
}
