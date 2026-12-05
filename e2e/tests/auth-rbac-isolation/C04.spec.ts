import { test, expect } from '@playwright/test';
import { OTP_TEST_CODE, TEST_PASSWORD, registerBuyer, registerSeller, uniqueIp } from '../../support/api';

test.beforeEach(({ context }) => context.setExtraHTTPHeaders({ 'X-Forwarded-For': uniqueIp() }));

// auth-rbac-isolation-C04: penjual login di web; perangkat peramban baru meminta OTP.
test('C04 penjual login di /seller/login lalu masuk /seller/dashboard', async ({ page, request }) => {
  const seller = await registerSeller(request, 'web-seller');
  await page.goto('/seller/login');
  await page.getByTestId('login-phone').fill(seller.phone);
  await page.getByTestId('login-password').fill(TEST_PASSWORD);
  await page.getByTestId('login-submit').click();

  await expect(page.getByTestId('login-otp')).toBeVisible(); // perangkat baru
  await page.getByTestId('login-otp').fill(OTP_TEST_CODE);
  await page.getByTestId('login-submit').click();

  await expect(page).toHaveURL(/\/seller\/dashboard$/);
  await expect(page.getByTestId('seller-dashboard')).toBeVisible();
});

// Browser journey 2: akun pembeli ditolak di login penjual, tetap di halaman login.
test('C04 akun pembeli di /seller/login ditolak dengan pesan role', async ({ page, request }) => {
  const buyer = await registerBuyer(request);
  await page.goto('/seller/login');
  await page.getByTestId('login-phone').fill(buyer.phone);
  await page.getByTestId('login-password').fill(TEST_PASSWORD);
  await page.getByTestId('login-submit').click();

  await expect(page.getByTestId('login-error')).toHaveText('Akun ini bukan akun penjual.');
  await expect(page).toHaveURL(/\/seller\/login$/);
});

test('C04 sesi penjual: daftar sesi dan cabut sesi lain', async ({ page, request, context }) => {
  const seller = await registerSeller(request, 'web-seller');
  await page.goto('/seller/login');
  await page.getByTestId('login-phone').fill(seller.phone);
  await page.getByTestId('login-password').fill(TEST_PASSWORD);
  await page.getByTestId('login-submit').click();
  await page.getByTestId('login-otp').fill(OTP_TEST_CODE);
  await page.getByTestId('login-submit').click();
  await expect(page).toHaveURL(/\/seller\/dashboard$/);

  await page.goto('/seller/account');
  const list = page.getByTestId('session-list');
  await expect(list.locator('li')).toHaveCount(2); // sesi pendaftaran API + sesi peramban ini
  await list.locator('[data-testid^="session-revoke-"]').click();
  await expect(list.locator('li')).toHaveCount(1);
  expect(context).toBeTruthy();
});
