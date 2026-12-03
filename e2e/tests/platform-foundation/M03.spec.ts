import { test, expect } from '@playwright/test';
import { expectError } from '../../support/api';

// platform-foundation-M03: /metrics tanpa Basic Auth (atau salah) -> 401, tanpa metrik bocor.
test('M03 tanpa Basic Auth', async ({ request }) => {
  const res = await request.get('/metrics');
  await expectError(res, 401, 'UNAUTHENTICATED', 'Autentikasi diperlukan.');
  expect(await res.text()).not.toContain('http_requests_total');
});

test('M03 kredensial salah', async ({ request }) => {
  const res = await request.get('/metrics', { headers: { Authorization: 'Basic ' + Buffer.from('metrics:salah').toString('base64') } });
  await expectError(res, 401, 'UNAUTHENTICATED');
});
