import { test, expect } from '@playwright/test';
import { expectError } from '../../support/api';
import { WA_VERIFY_TOKEN } from '../../fixtures/notifications';

// notifications-worker-N02: verifikasi webhook GET.
test('N02 verifikasi webhook memeriksa token', async ({ request }) => {
  const ok = await request.get(`/webhooks/whatsapp?hub.mode=subscribe&hub.verify_token=${WA_VERIFY_TOKEN}&hub.challenge=tantangan-42`);
  expect(ok.status()).toBe(200);
  expect(await ok.text()).toBe('tantangan-42');
  const bad = await request.get('/webhooks/whatsapp?hub.mode=subscribe&hub.verify_token=salah&hub.challenge=tantangan-42');
  await expectError(bad, 403, 'FORBIDDEN_ROLE', 'Verifikasi webhook gagal.');
  expect(await bad.text()).not.toContain('tantangan-42');
});
