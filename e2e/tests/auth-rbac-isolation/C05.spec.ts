import { test, expect } from '@playwright/test';
import { ADMIN_PASSWORD, cli, makeAdmin, totp, uniqueIp } from '../../support/api';
import { randomBytes } from 'node:crypto';

test.beforeEach(({ context }) => context.setExtraHTTPHeaders({ 'X-Forwarded-For': uniqueIp() }));

// auth-rbac-isolation-C05: email+password, pendaftaran TOTP pertama, kode pemulihan, lalu dasbor.
test('C05 admin login pertama mendaftarkan TOTP lalu masuk /admin/dashboard dengan cookie HttpOnly', async ({ page, context }) => {
  const email = `admin-${randomBytes(6).toString('hex')}@example.test`;
  cli(['admin:create', '--email', email]);

  await page.goto('/admin/login');
  await page.getByTestId('admin-email').fill(email);
  await page.getByTestId('admin-password').fill(ADMIN_PASSWORD);
  await page.getByTestId('admin-login-submit').click();

  await expect(page).toHaveURL(/\/admin\/mfa$/);
  const secret = (await page.getByTestId('admin-totp-secret').innerText()).trim();
  await page.getByTestId('admin-totp').fill(totp(secret));
  await page.getByTestId('admin-mfa-submit').click();

  await expect(page.getByTestId('admin-recovery-codes').locator('li')).toHaveCount(8);
  await page.getByTestId('admin-recovery-done').click();
  await expect(page).toHaveURL(/\/admin\/dashboard$/);
  await expect(page.getByTestId('admin-dashboard')).toBeVisible();

  const cookies = await context.cookies();
  expect(cookies.find((c) => c.name === 'ddk_admin')).toMatchObject({ httpOnly: true, sameSite: 'Strict' });
  expect(await page.evaluate(() => document.cookie)).not.toContain('ddk_admin');
});

test('C05 admin terdaftar login dengan TOTP lalu keluar', async ({ page, request, context }) => {
  const a = await makeAdmin(request);
  await page.goto('/admin/login');
  await page.getByTestId('admin-email').fill(a.email);
  await page.getByTestId('admin-password').fill(a.password);
  await page.getByTestId('admin-login-submit').click();
  await page.getByTestId('admin-totp').fill(totp(a.secret, 1)); // kode langkah ini sudah dipakai fixture
  await page.getByTestId('admin-mfa-submit').click();
  await expect(page).toHaveURL(/\/admin\/dashboard$/);

  await page.getByTestId('admin-logout').click();
  await expect(page).toHaveURL(/\/admin\/login$/);
  await page.goto('/admin/dashboard');
  await expect(page.getByTestId('error-message')).toHaveText('Anda tidak memiliki akses.');
  expect((await context.cookies()).find((c) => c.name === 'ddk_admin')?.value ?? '').toBe('');
});
