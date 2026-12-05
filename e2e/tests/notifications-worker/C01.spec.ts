import { test, expect } from '@playwright/test';
import { registerBuyer, sql } from '../../support/api';
import { enqueueOrderCreated, outboxStatus, seedNotifyOrder, stubRequests, waitFor } from '../../fixtures/notifications';

// notifications-worker-C01: pesanan baru memicu WA + FCM; worker mengirim keduanya, payload alarm benar.
test('C01 pesanan baru terkirim ke dua kanal', async ({ request }) => {
  const buyer = await registerBuyer(request);
  const o = seedNotifyOrder(buyer.user.id);
  enqueueOrderCreated(o);

  await waitFor(() => outboxStatus(o.orderId, 'WHATSAPP') === 'SENT' && outboxStatus(o.orderId, 'FCM') === 'SENT');
  expect(sql(`SELECT provider_message_id FROM notification_outbox WHERE order_id='${o.orderId}' AND channel='WHATSAPP'`)).toMatch(/^wamid\.STUB/);

  const reqs = await stubRequests(request);
  const fcm = reqs.find((r) => r.kind === 'fcm' && r.body?.message?.token === o.fcmToken)!;
  expect(fcm.body.message.android.notification.channel_id).toBe('new_order_alarm');
  expect(fcm.body.message.android.priority).toBe('high');
  expect(Object.keys(fcm.body.message.data).sort()).toEqual(['order_id', 'status', 'version']);

  const wa = reqs.find((r) => r.kind === 'wa' && JSON.stringify(r.body).includes(o.orderCode))!;
  const text = JSON.stringify(wa.body);
  expect(text).toContain('order_baru_penjual');
  expect(text).toContain('Rp110.000');
  expect(text).not.toContain('+6281200000001'); // nomor pembeli tidak pernah dikirim
});
