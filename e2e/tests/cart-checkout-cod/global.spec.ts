import { test, expect } from '@playwright/test';
import { expectError, sql } from '../../support/api';
import { order, ordersOf, ready, shop } from '../../support/checkout';

// Jam proses digeser: seluruh berkas ini berjalan serial setelah project `api` (lihat playwright.config.ts).
const shift = (request: import('@playwright/test').APIRequestContext, seconds: number) =>
  request.post('/__test__/clock/advance', { data: { seconds } });

// cart-checkout-cod-N06
test('N06 quote dipakai setelah 301 detik: 410 QUOTE_EXPIRED, tanpa order', async ({ request }) => {
  const { b, quoteId } = await ready(request, shop());
  expect((await shift(request, 301)).ok()).toBe(true);
  try {
    const res = await order(request, b, quoteId);
    await expectError(res, 410, 'QUOTE_EXPIRED', 'Penawaran sudah kedaluwarsa. Hitung ulang.');
    expect(ordersOf(b.user.id)).toBe(0);
    expect(sql(`SELECT count(*) FROM orders WHERE buyer_id='${b.user.id}'`)).toBe('0');
  } finally {
    await shift(request, -301);
  }
});
