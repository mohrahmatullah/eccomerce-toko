import { test, expect } from '@playwright/test';
import { API, clientHeaders } from '../../support/api';

// platform-foundation-C11: header keamanan ada pada setiap respons (sukses maupun galat).
for (const path of [`${API}/public/config`, '/healthz', `${API}/tidak-ada`, `${API}/buyer/cart`]) {
  test(`C11 header keamanan pada ${path}`, async ({ request }) => {
    const h = (await request.get(path, { headers: clientHeaders() })).headers();
    expect(h['strict-transport-security']).toMatch(/max-age=\d+/);
    expect(h['x-content-type-options']).toBe('nosniff');
    expect(h['referrer-policy']).toBeTruthy();
    expect(h['permissions-policy']).toContain('geolocation=(self)');
    expect(h['content-security-policy']).toContain("default-src 'none'");
  });
}
