import { test, expect } from '@playwright/test';
import { API, clientHeaders, expectError, OkEnvelope } from '../../support/api';

// platform-foundation-E04: limit > 50 ditolak dengan details[0] = {field:"limit", issue:"MAX_50"}.
test('E04 limit=500 -> VALIDATION_ERROR MAX_50', async ({ request }) => {
  const res = await request.get(`${API}/_test/items?limit=500`, { headers: clientHeaders() });
  const body = await expectError(res, 400, 'VALIDATION_ERROR');
  expect(body.error.details?.[0]).toEqual({ field: 'limit', issue: 'MAX_50' });
});

test('E04 limit=50 diterima, tanpa limit memakai bawaan', async ({ request }) => {
  for (const q of ['?limit=50', '']) {
    const res = await request.get(`${API}/_test/items${q}`, { headers: clientHeaders() });
    expect(res.status()).toBe(200);
    expect(((await res.json()) as OkEnvelope).meta.next_cursor).toBeNull();
  }
});
