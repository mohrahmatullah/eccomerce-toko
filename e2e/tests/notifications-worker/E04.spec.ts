import { test, expect } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { registerBuyer, sql } from '../../support/api';
import { outboxStatus, seedNotifyOrder, signWebhook, stubRequests, waitFor } from '../../fixtures/notifications';

// notifications-worker-E04: STOP -> opt-out; WA non-autentikasi berikutnya CANCELLED, tidak sampai ke provider.
test('E04 STOP menandai opt-out', async ({ request }) => {
  const buyer = await registerBuyer(request);
  const o = seedNotifyOrder(buyer.user.id);
  const raw = JSON.stringify({ entry: [{ changes: [{ value: { messages: [{ from: o.sellerPhone.replace('+', ''), text: { body: 'STOP' } }] } }] }] });
  const res = await request.post('/webhooks/whatsapp', { data: raw, headers: { 'content-type': 'application/json', 'X-Hub-Signature-256': signWebhook(raw) } });
  expect(res.status()).toBe(200);
  await waitFor(() => sql(`SELECT 1 FROM wa_opt_outs WHERE phone_hash = sha256(convert_to('${o.sellerPhone}','UTF8'))`) === '1');

  const rowId = randomUUID();
  sql(`INSERT INTO notification_outbox (id, channel, to_user_id, to_address, order_id, template, params) VALUES ('${rowId}', 'WHATSAPP', '${o.sellerId}', '${o.sellerPhone}', '${o.orderId}', 'pengingat_pesanan', '{"kode_pesanan":"${o.orderCode}","sisa_menit":"3","tautan":"https://app.daridanke.id/o/x"}'::jsonb)`);
  await waitFor(() => outboxStatus(o.orderId, 'WHATSAPP') === 'CANCELLED');
  const to = o.sellerPhone.replace('+', '');
  expect((await stubRequests(request)).some((r) => r.kind === 'wa' && r.body?.to === to)).toBe(false);
});
