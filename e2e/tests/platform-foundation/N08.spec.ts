import { test, expect, type APIResponse } from '@playwright/test';
import { API, clientHeaders, expectError } from '../../support/api';

// platform-foundation-N08: body 2 MB -> 400 VALIDATION_ERROR BODY_TOO_LARGE.
test('N08 body 2 MB ditolak', async ({ request }) => {
  // Server menjawab 400 sebelum seluruh body terbaca; di bawah beban, klien kadang melihat ECONNRESET/EPIPE
  // saat masih mengirim. Itu perilaku soket, bukan cacat batas body: ulangi (maks 3x) hanya pada galat soket.
  let res: APIResponse | undefined;
  for (let attempt = 1; attempt <= 3 && !res; attempt++) {
    try {
      res = await request.post(`${API}/_test/echo`, { headers: clientHeaders(), data: { name: 'a'.repeat(2 * 1024 * 1024) } });
    } catch (e) {
      if (attempt === 3 || !/ECONNRESET|EPIPE|socket hang up/i.test(String(e))) throw e;
    }
  }
  if (!res) throw new Error('unreachable');
  const body = await expectError(res, 400, 'VALIDATION_ERROR');
  expect(body.error.details?.[0].issue).toBe('BODY_TOO_LARGE');
});
