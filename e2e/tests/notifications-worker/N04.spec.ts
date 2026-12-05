import { test, expect } from '@playwright/test';
import { registerBuyer, sql } from '../../support/api';
import { WA_APP_SECRET, seedNotifyOrder, signWebhook, stubRequests, waitFor } from '../../fixtures/notifications';

// notifications-worker-N04: balasan "1" tidak menerima pesanan; hanya pesan bantuan.
test('N04 balasan 1 tidak menjalankan aksi bisnis', async ({ request }) => {
  void WA_APP_SECRET;
  const buyer = await registerBuyer(request);
  const o = seedNotifyOrder(buyer.user.id);
  const raw = JSON.stringify({
    entry: [{ changes: [{ value: { messages: [{ from: o.sellerPhone.replace('+', ''), text: { body: '1' } }] } }] }],
  });
  const res = await request.post('/webhooks/whatsapp', {
    data: raw,
    headers: { 'content-type': 'application/json', 'X-Hub-Signature-256': signWebhook(raw) },
  });
  expect(res.status()).toBe(200);
  const to = o.sellerPhone.replace('+', '');
  await waitFor(async () => (await stubRequests(request)).some((r) => r.kind === 'wa' && r.body?.to === to));
  const help = (await stubRequests(request)).find((r) => r.kind === 'wa' && r.body?.to === to)!;
  expect(help.body.text.body).toContain('Buka aplikasi untuk menindaklanjuti');
  expect(sql(`SELECT status FROM orders WHERE id='${o.orderId}'`)).toBe('PENDING_SELLER');
});
