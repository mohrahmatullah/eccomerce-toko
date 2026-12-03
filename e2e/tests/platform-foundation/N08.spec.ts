import { test, expect } from '@playwright/test';
import { API, clientHeaders, expectError } from '../../support/api';

// platform-foundation-N08: body 2 MB -> 400 VALIDATION_ERROR BODY_TOO_LARGE.
test('N08 body 2 MB ditolak', async ({ request }) => {
  const res = await request.post(`${API}/_test/echo`, { headers: clientHeaders(), data: { name: 'a'.repeat(2 * 1024 * 1024) } });
  const body = await expectError(res, 400, 'VALIDATION_ERROR');
  expect(body.error.details?.[0].issue).toBe('BODY_TOO_LARGE');
});
