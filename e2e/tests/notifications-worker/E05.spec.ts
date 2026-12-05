import { test, expect } from '@playwright/test';
import { registerBuyer, sql } from '../../support/api';
import { enqueueOrderCreated, outboxStatus, seedNotifyOrder, setWaMode, waitFor } from '../../fixtures/notifications';

// notifications-worker-E05: WhatsApp mati total -> FCM tetap terkirim, WA FAILED dengan retry terjadwal.
// Mengubah mode stub global, sehingga berkas ini berjalan serial (project api-global).
test('E05 provider WA 100 persen gagal', async ({ request }) => {
  await setWaMode(request, 'fail');
  try {
    const buyer = await registerBuyer(request);
    const o = seedNotifyOrder(buyer.user.id);
    enqueueOrderCreated(o);
    await waitFor(() => outboxStatus(o.orderId, 'WHATSAPP') === 'FAILED' && outboxStatus(o.orderId, 'FCM') === 'SENT');
    const wa = sql(`SELECT attempts || '|' || error_code || '|' || (next_attempt_at > now()) FROM notification_outbox WHERE order_id='${o.orderId}' AND channel='WHATSAPP'`);
    expect(wa).toMatch(/^[1-9]\|1\|true$/);
  } finally {
    await setWaMode(request, 'ok');
  }
});
