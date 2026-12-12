import { test, expect } from '@playwright/test';
import { uniqueIp } from '../../support/api';

test.beforeEach(({ context }) => context.setExtraHTTPHeaders({ 'X-Forwarded-For': uniqueIp() }));

// hardening-release-C08: dijalankan oleh project chromium, firefox, dan webkit (playwright.config.ts).
for (const path of ['/', '/seller/login', '/admin/login']) {
  test(`C08 ${path} pada 320 px tanpa scroll horizontal`, async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 640 });
    await page.goto(path);
    await page.waitForLoadState('networkidle');
    const { scroll, client } = await page.evaluate(() => ({
      scroll: document.documentElement.scrollWidth,
      client: document.documentElement.clientWidth,
    }));
    expect(scroll, `scrollWidth ${scroll} > clientWidth ${client}`).toBeLessThanOrEqual(client);
    await expect(page.locator('body')).toBeVisible();
    await expect(page.getByRole('heading').first()).toBeVisible();
  });
}
