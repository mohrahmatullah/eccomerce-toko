import { test, expect } from '@playwright/test';
import { API, clientHeaders, expectError } from '../../support/api';

// platform-foundation-M05: field tak dikenal (is_admin) ditolak dengan UNKNOWN_FIELD.
test('M05 field tambahan is_admin ditolak', async ({ request }) => {
  const res = await request.post(`${API}/_test/echo`, { headers: clientHeaders(), data: { name: 'budi', is_admin: true } });
  const body = await expectError(res, 400, 'VALIDATION_ERROR');
  expect(body.error.details?.some((d) => d.issue === 'UNKNOWN_FIELD')).toBe(true);
});

test('M05 karakter kontrol dibuang dari teks bebas', async ({ request }) => {
  const res = await request.post(`${API}/_test/echo`, { headers: clientHeaders(), data: { name: 'bu\u0000d\u0007i' } });
  expect(res.status()).toBe(200);
  expect((await res.json()).data.name).toBe('budi');
});
