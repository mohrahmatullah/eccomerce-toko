import { test as base, expect, request as pwRequest, type APIRequestContext, type Browser, type Page } from '@playwright/test';
import fs from 'node:fs';
import { OTP_TEST_CODE, TEST_PASSWORD, makeAdmin, registerBuyer, uniqueIp, type Registered } from '../../support/api';
import { adminStorageState } from '../../support/auth';
import { dashboardFixture, emulate4g, failStats, mockStats, readCount, seedNotifications, seedStrikes, sellerWithStore } from '../../fixtures/seller-workspace';
import { sql } from '../../support/api';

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

// seller-landing-dashboard-C01
test('C01 landing 320 px: hero, keunggulan, langkah, FAQ, CTA sticky menuju registrasi', async ({ page }) => {
  await mockStats(page);
  await page.setViewportSize({ width: 320, height: 640 });
  await page.goto('/');
  await expect(page.getByRole('heading', { level: 1 })).toContainText('Jualan ke tetangga sekitar, antar sendiri, terima tunai');
  await expect(page.getByTestId('landing-perks').locator('li')).toHaveCount(4);
  await expect(page.getByTestId('landing-steps').locator('li')).toHaveCount(4);
  await expect(page.getByTestId('landing-faq')).toBeVisible();
  await expect(page.getByTestId('landing-stats')).toBeVisible();
  await expect(page.getByTestId('landing-sticky-cta')).toBeInViewport();
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
  expect(overflow).toBe(false);
  await expect(page.getByTestId('landing-cta-register')).toHaveAttribute('href', '/seller/register');
  await page.getByTestId('landing-cta-register').click();
  // Wizard toko butuh sesi: tanpa sesi guard rute mengarah ke login (celah A62: belum ada pendaftaran akun di web).
  await expect(page).toHaveURL(/\/seller\/(register|login)/);
});

// seller-landing-dashboard-C02 dan E03
test('C02 dasbor menampilkan lima metrik fixture dan peringatan strike', async ({ page, api }) => {
  const w = await dashboardFixture(api);
  seedStrikes(w.seller.user.id, 3);
  await loginSellerWeb(page, w.seller);
  await expect(page.getByTestId('metric-orders')).toHaveText('3');
  await expect(page.getByTestId('metric-cash')).toContainText('30.000');
  await expect(page.getByTestId('metric-accept')).toBeVisible();
  await expect(page.getByTestId('metric-rating')).toBeVisible();
  await expect(page.getByTestId('metric-strikes')).toHaveText('3');
  await expect(page.getByTestId('dashboard-warning')).toContainText('Satu strike lagi menangguhkan toko Anda');
});

// seller-landing-dashboard-C03
test('C03 notifikasi: tandai dibaca menambah notification_reads', async ({ page, api }) => {
  const w = await sellerWithStore(api);
  seedNotifications(w.seller.user.id);
  await loginSellerWeb(page, w.seller);
  await page.goto('/seller/notifications');
  await expect(page.getByTestId('notification-item')).toHaveCount(2);
  await page.getByTestId('notification-mark').first().click();
  await expect(page.getByTestId('notification-read')).toHaveCount(1);
  expect(readCount(w.seller.user.id)).toBe(1);
});

// seller-landing-dashboard-C04
test('C04 pengaturan suara tersimpan setelah muat ulang', async ({ page, api }) => {
  const w = await sellerWithStore(api);
  await loginSellerWeb(page, w.seller);
  await page.goto('/seller/notifications');
  const t = page.getByTestId('sound-toggle');
  await expect(t).toBeChecked();
  await t.uncheck();
  await page.reload();
  await expect(page.getByTestId('sound-toggle')).not.toBeChecked();
});

// seller-landing-dashboard-C05
test('C05 login penjual mengarah ke dasbor', async ({ page, api }) => {
  const w = await sellerWithStore(api);
  await loginSellerWeb(page, w.seller);
  await expect(page.getByTestId('seller-dashboard')).toBeVisible();
});

// seller-landing-dashboard-C09
test('C09 manifest valid dan service worker aktif', async ({ page, request }) => {
  await page.goto('/');
  const res = await request.get('/manifest.webmanifest', { baseURL: page.url() });
  expect(res.status()).toBe(200);
  const m = await res.json();
  expect(m.name).toBeTruthy();
  expect(m.display).toBe('standalone');
  expect(m.start_url).toBe('/seller/dashboard');
  expect(m.icons.length).toBeGreaterThan(0);
  const active = await page.evaluate(async () => !!(await navigator.serviceWorker.ready).active);
  expect(active).toBe(true);
});

// seller-landing-dashboard-N02
test('N02 tanpa sesi dasbor mengarah ke login', async ({ page }) => {
  await page.goto('/seller/dashboard');
  await expect(page).toHaveURL(/\/seller\/login/);
  await expect(page.getByTestId('metric-orders')).toHaveCount(0);
});

// seller-landing-dashboard-N04
test('N04 akun pembeli di halaman login penjual: ROLE_MISMATCH tanpa sesi', async ({ page, api }) => {
  const b = await registerBuyer(api);
  await page.goto('/seller/login');
  await page.getByTestId('login-phone').fill(b.phone);
  await page.getByTestId('login-password').fill(TEST_PASSWORD);
  await page.getByTestId('login-submit').click();
  await expect(page.getByTestId('login-error')).toContainText('Akun ini bukan akun penjual.');
  await expect(page).toHaveURL(/\/seller\/login/);
  const tokens = await page.evaluate(() => Object.keys(localStorage).filter((k) => k.includes('token')));
  expect(tokens).toEqual([]);
});

// seller-landing-dashboard-E01
test('E01 statistik gagal: bagian tersembunyi tanpa galat', async ({ page }) => {
  await failStats(page);
  await page.goto('/');
  await expect(page.getByTestId('landing-hero')).toBeVisible();
  await page.waitForLoadState('networkidle');
  await expect(page.getByTestId('landing-stats')).toHaveCount(0);
  await expect(page.getByRole('alert')).toHaveCount(0);
});

// seller-landing-dashboard-E02
test('E02 offline setelah kunjungan pertama: shell tampil dari cache', async ({ page, context }) => {
  await page.goto('/');
  await page.evaluate(async () => void (await navigator.serviceWorker.ready));
  await page.reload(); // kini dikendalikan service worker
  await page.waitForFunction(() => !!navigator.serviceWorker.controller);
  await context.setOffline(true);
  await page.reload();
  await expect(page.getByTestId('landing-hero')).toBeVisible();
  await context.setOffline(false);
});

// seller-landing-dashboard-E03
test('E03 penjual baru tanpa order: semua metrik 0', async ({ page, api }) => {
  const w = await sellerWithStore(api);
  await loginSellerWeb(page, w.seller);
  await expect(page.getByTestId('metric-orders')).toHaveText('0');
  await expect(page.getByTestId('metric-cash')).toContainText('0');
  await expect(page.getByTestId('metric-strikes')).toHaveText('0');
});

// seller-landing-dashboard-E04
test('E04 toko PENDING_REVIEW: status verifikasi tanpa kartu metrik', async ({ page, api }) => {
  const w = await dashboardFixture(api);
  sql(`UPDATE stores SET status='PENDING_REVIEW' WHERE id='${w.store}'`);
  await loginSellerWeb(page, w.seller);
  await expect(page.getByTestId('dashboard-status')).toContainText('diverifikasi');
  await expect(page.getByTestId('dashboard-metrics')).toHaveCount(0);
});

// seller-landing-dashboard-E05
test('E05 izin push ditolak: petunjuk dan tanpa langganan', async ({ page, api }) => {
  const w = await sellerWithStore(api);
  await page.addInitScript(() => {
    Object.defineProperty(window, 'Notification', {
      value: { permission: 'default', requestPermission: async () => 'denied' },
      configurable: true,
    });
  });
  await loginSellerWeb(page, w.seller);
  await page.goto('/seller/notifications');
  await page.getByTestId('enable-push').click();
  await expect(page.getByTestId('push-hint')).toContainText('Izin notifikasi ditolak');
  expect(sql(`SELECT count(*) FROM web_push_subscriptions WHERE user_id='${w.seller.user.id}'`)).toBe('0');
});

// seller-landing-dashboard-E06
test('E06 LCP < 2500 ms pada emulasi 4G; HTML awal memuat hero dan og:title', async ({ page, request, baseURL }) => {
  const html = await (await request.get(baseURL! + '/')).text();
  expect(html).toContain('Jualan ke tetangga sekitar, antar sendiri, terima tunai');
  expect(html).toContain('og:title');
  await emulate4g(page);
  await mockStats(page);
  await page.addInitScript(() => {
    (window as unknown as { __lcp: number }).__lcp = 0;
    new PerformanceObserver((l) => {
      for (const e of l.getEntries()) (window as unknown as { __lcp: number }).__lcp = e.startTime;
    }).observe({ type: 'largest-contentful-paint', buffered: true });
  });
  await page.goto('/', { waitUntil: 'load' });
  await page.waitForTimeout(500);
  const lcp = await page.evaluate(() => (window as unknown as { __lcp: number }).__lcp);
  expect(lcp).toBeGreaterThan(0);
  expect(lcp).toBeLessThan(2500);
});

// seller-landing-dashboard-M02
test('M02 sesi admin di /seller/dashboard: penolakan AUDIENCE_MISMATCH', async ({ browser, baseURL, api }) => {
  const admin = await makeAdmin(api, 'OPS_ADMIN');
  const { ctx, page } = await adminPage(browser, baseURL!, admin, 'OPS_ADMIN');
  await page.goto('/seller/dashboard');
  await expect(page.getByTestId('dashboard-forbidden')).toHaveText('Sesi tidak berlaku untuk aplikasi ini.');
  await expect(page.getByTestId('metric-orders')).toHaveCount(0);
  await ctx.close();
});
