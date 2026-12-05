import { test, expect } from '@playwright/test';
import { registerSeller, uniqueIp } from '../../support/api';
import { tokenStorageState } from '../../support/auth';

test.beforeEach(({ context }) => context.setExtraHTTPHeaders({ 'X-Forwarded-For': uniqueIp() }));

// auth-rbac-isolation-M07: sesi penjual membuka /admin/dashboard lewat URL langsung.
test('M07 penjual membuka /admin/dashboard melihat penolakan tanpa data', async ({ browser, request, baseURL }) => {
  const seller = await registerSeller(request, 'web-seller');
  const ctx = await browser.newContext({
    baseURL,
    storageState: tokenStorageState(seller, new URL(baseURL!).origin),
    extraHTTPHeaders: { 'X-Forwarded-For': uniqueIp() },
  });
  const page = await ctx.newPage();
  const res = await page.goto('/admin/dashboard');

  expect(res?.status()).toBe(403);
  await expect(page.getByTestId('error-message')).toHaveText('Anda tidak memiliki akses.');
  await expect(page.getByTestId('admin-dashboard')).toHaveCount(0);
  await ctx.close();
});

test('M07 tanpa login, /seller/account mengarah ke /seller/login', async ({ page }) => {
  await page.goto('/seller/account');
  await expect(page).toHaveURL(/\/seller\/login$/);
});
