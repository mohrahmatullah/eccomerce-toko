import { test, expect } from '@playwright/test';
import { makeAdmin, uniqueIp } from '../../support/api';

test.beforeEach(({ context }) => context.setExtraHTTPHeaders({ 'X-Forwarded-For': uniqueIp() }));

// auth-rbac-isolation-N11: TOTP salah di /admin/mfa: pesan id-ID, tanpa sesi.
test('N11 TOTP salah menampilkan pesan dan tidak membuat sesi', async ({ page, request, context }) => {
  const a = await makeAdmin(request);
  await page.goto('/admin/login');
  await page.getByTestId('admin-email').fill(a.email);
  await page.getByTestId('admin-password').fill(a.password);
  await page.getByTestId('admin-login-submit').click();
  await page.getByTestId('admin-totp').fill('000000');
  await page.getByTestId('admin-mfa-submit').click();

  await expect(page.getByTestId('admin-mfa-error')).toHaveText('Kode verifikasi salah.');
  await expect(page).toHaveURL(/\/admin\/mfa$/);
  expect((await context.cookies()).find((c) => c.name === 'ddk_admin')).toBeUndefined();
});

test('N11 /admin/mfa tanpa mfa_token kembali ke /admin/login', async ({ page }) => {
  await page.goto('/admin/mfa');
  await expect(page).toHaveURL(/\/admin\/login$/);
});
