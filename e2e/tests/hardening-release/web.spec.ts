import { expect } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { OTP_TEST_CODE, TEST_PASSWORD, registerSeller } from '../../support/api';
import { adminPage, makeAdmin, test } from '../../fixtures/admin';

const BLOCKING = ['serious', 'critical'];

async function scan(page: import('@playwright/test').Page) {
  const r = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']).analyze();
  return r.violations
    .filter((v) => BLOCKING.includes(v.impact ?? ''))
    .map((v) => `${v.id} (${v.impact}): ${v.nodes.slice(0, 3).map((n) => n.target.join(' ')).join(' | ')}`);
}

// hardening-release-C09
test('C09 axe WCAG AA: tanpa pelanggaran serius/kritis pada halaman kunci', async ({ page, browser, baseURL, api }) => {
  test.setTimeout(120_000);
  const found: Record<string, string[]> = {};
  for (const path of ['/', '/seller/login', '/admin/login']) {
    await page.goto(path);
    await page.waitForLoadState('networkidle');
    found[path] = await scan(page);
  }
  // /seller/dashboard dengan sesi penjual nyata
  const seller = await registerSeller(api, 'web-seller');
  await page.goto('/seller/login');
  await page.getByTestId('login-phone').fill(seller.phone);
  await page.getByTestId('login-password').fill(TEST_PASSWORD);
  await page.getByTestId('login-submit').click();
  await page.getByTestId('login-otp').fill(OTP_TEST_CODE);
  await page.getByTestId('login-submit').click();
  await expect(page).toHaveURL(/\/seller\/dashboard$/);
  await expect(page.getByTestId('seller-dashboard')).toBeVisible();
  found['/seller/dashboard'] = await scan(page);
  // /admin/dashboard dengan sesi admin nyata
  const sa = await makeAdmin(api, 'SUPER_ADMIN');
  const { ctx, page: ap } = await adminPage(browser, baseURL!, sa, 'SUPER_ADMIN');
  await ap.goto('/admin/dashboard');
  await expect(ap.getByTestId('nav-dashboard')).toBeVisible();
  await ap.waitForLoadState('networkidle');
  found['/admin/dashboard'] = await scan(ap);
  await ctx.close();
  expect(found).toEqual({ '/': [], '/seller/login': [], '/admin/login': [], '/seller/dashboard': [], '/admin/dashboard': [] });
});
