import { test as base, expect, request as pwRequest, type APIRequestContext, type Browser, type Page } from '@playwright/test';
import fs from 'node:fs';
import { API, OTP_TEST_CODE, TEST_PASSWORD, expectError, makeAdmin, sql, uniqueIp, type Registered } from '../../support/api';
import { adminStorageState } from '../../support/auth';
import { delivered, disputeStatus, mediator, opened, sellerCall } from '../../fixtures/disputes';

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

// disputes-refunds-C04
test('C04 penjual menyetujui refund dari web', async ({ page, api }) => {
  const d = await delivered(api);
  const id = await opened(api, d);
  await loginSellerWeb(page, d.w.seller);
  await page.goto('/seller/disputes');
  await expect(page.getByTestId('dispute-row')).toHaveCount(1);
  await page.getByTestId('dispute-row').click();
  await expect(page.getByTestId('dispute-deadline')).toBeVisible();
  await page.getByTestId('dispute-accept').click();
  await expect(page.getByTestId('dispute-status')).toContainText('Refund disetujui');
  expect(disputeStatus(id)).toBe('RESOLVED_REFUND');
  await expect(page.getByTestId('refund-mark-paid')).toBeDisabled();
  await page.getByLabel('Catatan pembayaran').fill('Tunai diserahkan ke pembeli');
  await page.getByTestId('refund-mark-paid').click();
  await expect(page.getByTestId('refund-awaiting')).toBeVisible();
  expect(sql(`SELECT status FROM refund_ledger WHERE dispute_id='${id}'`)).toBe('SELLER_CLAIMS_PAID');
});

// disputes-refunds-C05
test('C05 mediator memutuskan refund penuh dari web', async ({ browser, baseURL, api }) => {
  const d = await delivered(api);
  const id = await opened(api, d);
  await sellerCall(api, d, 'post', `/disputes/${id}/respond`, { action: 'CONTEST', message: 'Barang dikirim utuh' });
  const md = await mediator(api);
  const { ctx, page } = await adminPage(browser, baseURL!, md, 'DISPUTE_MEDIATOR');
  await page.goto(`/admin/disputes/${id}`);
  await expect(page.getByTestId('admin-dispute-detail')).toBeVisible();
  await expect(page.getByTestId('handover-log')).toBeVisible();
  await page.getByLabel('Keputusan', { exact: true }).selectOption('REFUND_FULL');
  await page.getByTestId('decision-note').fill('Foto menunjukkan telur pecah');
  await page.getByTestId('decision-submit').click();
  await expect(page.getByTestId('dispute-decision')).toBeVisible();
  expect(disputeStatus(id)).toBe('RESOLVED_REFUND');
  expect(sql(`SELECT count(*) FROM admin_audit_logs WHERE target_id='${id}'`)).not.toBe('0');
  await ctx.close();
});

// disputes-refunds-N05
test('N05 penjual lain membuka sengketa: tidak ditemukan', async ({ page, api }) => {
  const a = await delivered(api);
  const b = await delivered(api);
  const id = await opened(api, a);
  await loginSellerWeb(page, b.w.seller);
  await page.goto(`/seller/disputes/${id}`);
  await expect(page.getByTestId('dispute-not-found')).toBeVisible();
});

// disputes-refunds-M05
test('M05 penjual membuka /admin/disputes: ditolak', async ({ page, api }) => {
  const d = await delivered(api);
  await loginSellerWeb(page, d.w.seller);
  await page.goto('/admin/disputes');
  await expect(page.getByTestId('error-message')).toContainText('Anda tidak memiliki akses.');
});
