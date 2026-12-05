import { test, expect } from '@playwright/test';
import { registerBuyer, sql } from '../../support/api';
import { seedNotifyOrder, signWebhook, stubRequests, waitFor } from '../../fixtures/notifications';

// notifications-worker-M02: pesan "ACCEPT <kode>" bertanda tangan valid tidak mengubah status order.
test('M02 perintah menyamar tidak mengubah order', async ({ request }) => {
  const buyer = await registerBuyer(request);
  const o = seedNotifyOrder(buyer.user.id);
  const raw = JSON.stringify({ entry: [{ changes: [{ value: { messages: [{ from: o.sellerPhone.replace('+', ''), text: { body: `ACCEPT ${o.orderCode}` } }] } }] }] });
  const res = await request.post('/webhooks/whatsapp', { data: raw, headers: { 'content-type': 'application/json', 'X-Hub-Signature-256': signWebhook(raw) } });
  expect(res.status()).toBe(200);
  const to = o.sellerPhone.replace('+', '');
  await waitFor(async () => (await stubRequests(request)).some((r) => r.kind === 'wa' && r.body?.to === to));
  expect(sql(`SELECT status FROM orders WHERE id='${o.orderId}'`)).toBe('PENDING_SELLER');
  expect(sql(`SELECT count(*) FROM order_status_history WHERE order_id='${o.orderId}'`)).toBe('0');
});
