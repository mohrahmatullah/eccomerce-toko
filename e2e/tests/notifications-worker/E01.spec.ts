import { test, expect } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { sql } from '../../support/api';
import { signWebhook, waitFor } from '../../fixtures/notifications';

// notifications-worker-E01: payload status yang sama dikirim dua kali -> update sekali, keduanya 200.
test('E01 replay webhook idempoten', async ({ request }) => {
  const id = randomUUID();
  const wamid = `wamid.E01-${id}`;
  sql(`INSERT INTO notification_outbox (id, channel, to_address, template, params, status, provider_message_id, sent_at) VALUES ('${id}', 'WHATSAPP', '+6281200000099', 'order_baru_penjual', '{}'::jsonb, 'SENT', '${wamid}', now())`);
  const raw = JSON.stringify({ entry: [{ changes: [{ value: { statuses: [{ id: wamid, status: 'delivered' }] } }] }] });
  const post = () => request.post('/webhooks/whatsapp', { data: raw, headers: { 'content-type': 'application/json', 'X-Hub-Signature-256': signWebhook(raw) } });

  expect((await post()).status()).toBe(200);
  const first = await waitFor(() => (sql(`SELECT status FROM notification_outbox WHERE id='${id}'`) === 'DELIVERED' ? sql(`SELECT delivered_at FROM notification_outbox WHERE id='${id}'`) : ''));
  expect((await post()).status()).toBe(200);
  await new Promise((r) => setTimeout(r, 500));
  expect(sql(`SELECT delivered_at FROM notification_outbox WHERE id='${id}'`)).toBe(first);
});
