import { test, expect } from '@playwright/test';
import { expectError } from '../../support/api';

// notifications-worker-N01: tanda tangan webhook salah atau hilang -> 401.
test('N01 webhook tanpa tanda tangan sah ditolak', async ({ request }) => {
  const data = { entry: [{ changes: [{ value: { statuses: [{ id: 'wamid.NONE', status: 'delivered' }] } }] }] };
  const missing = await request.post('/webhooks/whatsapp', { data });
  await expectError(missing, 401, 'UNAUTHENTICATED', 'Tanda tangan tidak valid.');
  const wrong = await request.post('/webhooks/whatsapp', { data, headers: { 'X-Hub-Signature-256': 'sha256=deadbeef' } });
  await expectError(wrong, 401, 'UNAUTHENTICATED', 'Tanda tangan tidak valid.');
});
