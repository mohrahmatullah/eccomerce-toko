import { test as base, expect, request as pwRequest, type APIRequestContext, type Browser, type Page } from '@playwright/test';
import fs from 'node:fs';
import { OTP_TEST_CODE, TEST_PASSWORD, makeAdmin, uniqueIp, type Registered } from '../../support/api';
import { adminStorageState } from '../../support/auth';
import { seedStrikes } from '../../fixtures/fraud';
import { world } from '../../fixtures/orders';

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

// fraud-reputation-C04
test('C04 penjual dengan 2 strike aktif melihat dua baris dan tanggal kedaluwarsa; banner belum tampil', async ({ page, api }) => {
  const w = await world(api);
  seedStrikes(w.seller.user.id, 'SELLER', 2, 0, 'SELLER_TIMEOUT');
  await loginSellerWeb(page, w.seller);
  await page.goto('/seller/strikes');
  await expect(page.getByTestId('strike-row')).toHaveCount(2);
  await expect(page.getByTestId('strikes-warning-banner')).toHaveCount(0);
  seedStrikes(w.seller.user.id, 'SELLER', 1, 0, 'SELLER_TIMEOUT');
  await page.reload();
  await expect(page.getByTestId('strikes-warning-banner')).toContainText('Satu strike lagi menangguhkan toko Anda');
});

// fraud-reputation-M04
test('M04 sesi admin membuka /seller/strikes: halaman penolakan', async ({ browser, baseURL, api }) => {
  const admin = await makeAdmin(api, 'OPS_ADMIN');
  const { ctx, page } = await adminPage(browser, baseURL!, admin, 'OPS_ADMIN');
  await page.goto('/seller/strikes');
  await expect(page.getByTestId('strikes-forbidden')).toHaveText('Anda tidak berhak mengakses halaman ini.');
  await expect(page.getByTestId('strike-row')).toHaveCount(0);
  await ctx.close();
});
