import { test as base, expect, request as pwRequest, type APIRequestContext, type Browser, type Page } from '@playwright/test';
import fs from 'node:fs';
import { API, OTP_TEST_CODE, TEST_PASSWORD, expectError, makeAdmin, sql, uniqueIp, type Registered } from '../../support/api';
import { adminStorageState } from '../../support/auth';
import { advance, place, status, stock, strikes, world } from '../../fixtures/orders';

// Tes halaman web (project `chromium`); data dibuat lewat API/SQL, tiap skenario punya akun sendiri.
const test = base.extend<{ api: APIRequestContext }>({
  api: async ({}, use) => {
    const ctx = await pwRequest.newContext({ baseURL: process.env.E2E_API_URL ?? 'http://127.0.0.1:8080' });
    await use(ctx);
    await ctx.dispose();
  },
});
test.beforeEach(({ context }) => context.setExtraHTTPHeaders({ 'X-Forwarded-For': uniqueIp() }));

async function loginSellerWeb(page: Page, seller: Registered) {
  await page.goto('/seller/login');
  await page.getByTestId('login-phone').fill(seller.phone);
  await page.getByTestId('login-password').fill(TEST_PASSWORD);
  await page.getByTestId('login-submit').click();
  await page.getByTestId('login-otp').fill(OTP_TEST_CODE);
  await page.getByTestId('login-submit').click();
  await expect(page).toHaveURL(/\/seller\/dashboard$/);
}

async function adminPage(browser: Browser, baseURL: string, admin: Parameters<typeof adminStorageState>[0], role: string) {
  const state = JSON.parse(fs.readFileSync(adminStorageState(admin, new URL(baseURL).hostname), 'utf8'));
  state.origins = [{ origin: new URL(baseURL).origin, localStorage: [{ name: 'ddk_admin_role', value: role }] }];
  const ctx = await browser.newContext({ baseURL, storageState: state, extraHTTPHeaders: { 'X-Forwarded-For': uniqueIp() } });
  return { ctx, page: await ctx.newPage() };
}

// order-lifecycle-handover-C04
test('C04 penjual menolak, membatalkan dengan peringatan strike, dan mengekspor CSV', async ({ page, api }) => {
  const w = await world(api, { stock: 10 });
  const a = await place(api, w, 1);
  const b = await place(api, w, 2);
  await advance(api, w, b, 'PREPARING');
  await loginSellerWeb(page, w.seller);

  await page.goto(`/seller/orders/${a.id}`);
  await page.getByLabel('Alasan tolak').selectOption('OUT_OF_STOCK');
  await page.getByTestId('reject').click();
  await expect(page.getByTestId('order-status')).toContainText('Ditolak penjual');
  expect(status(a.id)).toBe('REJECTED_BY_SELLER');
  expect(stock(w.tomat)).toBe(8);

  await page.goto(`/seller/orders/${b.id}`);
  await expect(page.getByTestId('cancel-warning')).toContainText('Pembatalan dapat menambah strike');
  await expect(page.getByTestId('cancel')).toBeDisabled();
  await page.getByLabel('Alasan batal').selectOption('OUT_OF_STOCK');
  await page.getByTestId('cancel').click();
  await expect(page.getByTestId('order-status')).toContainText('Dibatalkan penjual');
  expect(strikes(b.id, 'SELLER_CANCEL')).toBe(1);
  expect(stock(w.tomat)).toBe(10);

  await page.goto('/seller/orders');
  const [download] = await Promise.all([page.waitForEvent('download'), page.getByTestId('orders-export').click()]);
  const csv = fs.readFileSync((await download.path())!, 'utf8');
  expect(csv.split('\n')[0]).toBe('order_code,status,total_amount,delivered_at');
  expect(csv.trim().split('\n')).toHaveLength(3);
});

// order-lifecycle-handover-N04 (web)
test('N04 terima gagal karena stok: pesan, tawaran sesuaikan stok, status tetap', async ({ page, api }) => {
  const w = await world(api, { stock: 5 });
  const p = await place(api, w, 2);
  sql(`UPDATE products SET stock=1 WHERE id='${w.tomat}'`);
  await loginSellerWeb(page, w.seller);
  await page.goto(`/seller/orders/${p.id}`);
  await page.getByTestId('accept').click();
  await expect(page.getByTestId('stock-short')).toContainText('Sesuaikan stok');
  await expect(page.getByTestId('order-status')).toContainText('Menunggu penjual');
  expect(status(p.id)).toBe('PENDING_SELLER');
});

// order-lifecycle-handover-N05 (web)
test('N05 tolak/batal tanpa alasan: tombol nonaktif dan tidak ada request', async ({ page, api }) => {
  const w = await world(api);
  const p = await place(api, w, 1);
  await loginSellerWeb(page, w.seller);
  const posts: string[] = [];
  page.on('request', (r) => r.method() === 'POST' && /\/seller\/orders\//.test(r.url()) && posts.push(r.url()));
  await page.goto(`/seller/orders/${p.id}`);
  await expect(page.getByTestId('reject')).toBeDisabled();
  await page.getByTestId('reject').click({ force: true });
  expect(posts).toHaveLength(0);
  expect(status(p.id)).toBe('PENDING_SELLER');
});

// order-lifecycle-handover-C05
test('C05 OPS_ADMIN membatalkan paksa: CANCELLED_BY_SELLER oleh ADMIN, stok kembali, audit, tanpa strike', async ({ browser, baseURL, api }) => {
  const w = await world(api, { stock: 10 });
  const p = await place(api, w, 2);
  await advance(api, w, p, 'PREPARING');
  expect(stock(w.tomat)).toBe(8);
  const admin = await makeAdmin(api, 'OPS_ADMIN');
  const { ctx, page } = await adminPage(browser, baseURL!, admin, 'OPS_ADMIN');
  await page.goto(`/admin/orders/${p.id}`);
  await page.getByLabel('Alasan batalkan paksa').fill('Toko tutup mendadak');
  await page.getByTestId('force-cancel').click();
  await expect(page.getByTestId('order-status')).toContainText('Dibatalkan penjual');
  expect(status(p.id)).toBe('CANCELLED_BY_SELLER');
  expect(sql(`SELECT cancelled_by FROM orders WHERE id='${p.id}'`)).toBe('ADMIN');
  expect(stock(w.tomat)).toBe(10);
  expect(sql(`SELECT count(*) FROM admin_audit_logs WHERE action='ORDER_FORCE_CANCEL' AND target_id='${p.id}'`)).toBe('1');
  expect(sql(`SELECT count(*) FROM strikes WHERE order_id='${p.id}'`)).toBe('0');
  await ctx.close();
});

// order-lifecycle-handover-M05
test('M05 SUPPORT_VIEWER: tombol tidak tampil dan API force-cancel 403', async ({ browser, baseURL, api }) => {
  const w = await world(api);
  const p = await place(api, w, 1);
  await advance(api, w, p, 'PREPARING');
  const viewer = await makeAdmin(api, 'SUPPORT_VIEWER');
  const { ctx, page } = await adminPage(browser, baseURL!, viewer, 'SUPPORT_VIEWER');
  await page.goto(`/admin/orders/${p.id}`);
  await expect(page.getByTestId('admin-order-detail')).toBeVisible();
  await expect(page.getByTestId('force-cancel')).toHaveCount(0);
  const res = await api.post(`${API}/admin/orders/${p.id}/force-cancel`, { headers: viewer.session, data: { reason: 'coba' } });
  await expectError(res, 403, 'FORBIDDEN_ROLE');
  expect(status(p.id)).toBe('PREPARING');
  await ctx.close();
});
