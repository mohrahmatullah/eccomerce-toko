import { test, expect } from '@playwright/test';
import { API, expectError, registerBuyer, sql } from '../../support/api';
import { auth } from '../../support/stores';
import { integrity } from '../../support/checkout';
import { sellerHeaders } from '../../fixtures/orders';
import { dashboardFixture, readCount, seedNotifications, sellerWithStore } from '../../fixtures/seller-workspace';

// seller-landing-dashboard-N01
test('N01 token pembeli ke dashboard: 403 FORBIDDEN_ROLE', async ({ request }) => {
  const b = await registerBuyer(request);
  await expectError(await request.get(`${API}/seller/dashboard`, { headers: { ...auth(b), ...integrity } }), 403, 'FORBIDDEN_ROLE');
});

// seller-landing-dashboard-N03 dan M04
test('N03/M04 period tidak valid atau berisi SQL: 400 VALIDATION_ERROR', async ({ request }) => {
  const w = await sellerWithStore(request);
  for (const p of ['1y', encodeURIComponent("today'; DROP TABLE orders;--"), '']) {
    const r = await request.get(`${API}/seller/dashboard?period=${p}`, { headers: sellerHeaders(w) });
    await expectError(r, 400, 'VALIDATION_ERROR', 'Input tidak valid.');
  }
  expect(sql(`SELECT count(*) FROM information_schema.tables WHERE table_name='orders'`)).toBe('1');
  const ok = await request.get(`${API}/seller/dashboard?period=7d`, { headers: sellerHeaders(w) });
  expect(ok.status()).toBe(200);
});

// seller-landing-dashboard-N05
test('N05 menandai notifikasi milik penjual lain: 404 dan tidak berubah', async ({ request }) => {
  const a = await sellerWithStore(request);
  const c = await sellerWithStore(request);
  const [theirs] = seedNotifications(c.seller.user.id, ['order_baru_penjual']);
  const r = await request.post(`${API}/seller/notifications/${theirs}/read`, { headers: sellerHeaders(a), data: {} });
  await expectError(r, 404, 'NOT_FOUND', 'Data tidak ditemukan.');
  expect(readCount(a.seller.user.id) + readCount(c.seller.user.id)).toBe(0);
});

// seller-landing-dashboard-M01
test('M01 token pembeli ke notifikasi: 403 FORBIDDEN_ROLE', async ({ request }) => {
  const b = await registerBuyer(request);
  await expectError(await request.get(`${API}/seller/notifications`, { headers: { ...auth(b), ...integrity } }), 403, 'FORBIDDEN_ROLE');
});

// seller-landing-dashboard-M03
test('M03 store_id toko lain diabaikan', async ({ request }) => {
  const a = await dashboardFixture(request);
  const c = await sellerWithStore(request);
  const r = await request.get(`${API}/seller/dashboard?store_id=${c.store}`, { headers: sellerHeaders(a) });
  expect(r.status()).toBe(200);
  const d = (await r.json()).data;
  expect(d.orders_today).toBe(3);
  expect(d.cash_today).toBe(30000);
  const mine = (await (await request.get(`${API}/seller/dashboard?store_id=${a.store}`, { headers: sellerHeaders(c) })).json()).data;
  expect(mine.orders_today).toBe(0);
});
