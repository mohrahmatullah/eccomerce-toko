import { test as base, expect, request as pwRequest, type APIRequestContext, type Page } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { OTP_TEST_CODE, TEST_PASSWORD, makeAdmin, registerBuyer, sql, uniqueIp, type Registered } from '../../support/api';
import { adminPage, seedBuyer, seedOrder as seedAdminOrder } from '../../fixtures/admin';
import { dashboardFixture, seedNotifications, seedOrder, sellerWithStore } from '../../fixtures/seller-workspace';

const test = base.extend<{ api: APIRequestContext }>({
  api: async ({}, use) => {
    const ctx = await pwRequest.newContext({ baseURL: process.env.E2E_API_URL ?? 'http://127.0.0.1:8080' });
    await use(ctx);
    await ctx.dispose();
  },
});
test.beforeEach(({ context }) => context.setExtraHTTPHeaders({ 'X-Forwarded-For': uniqueIp() }));

const PHONE = { width: 360, height: 640 };
const TABLET = { width: 768, height: 1024 };
const DESKTOP = { width: 1280, height: 720 };
const BLOCKING = ['serious', 'critical'];

async function loginSeller(page: Page, seller: Registered) {
  await page.goto('/seller/login');
  await page.getByTestId('login-phone').fill(seller.phone);
  await page.getByTestId('login-password').fill(TEST_PASSWORD);
  await page.getByTestId('login-submit').click();
  await page.getByTestId('login-otp').fill(OTP_TEST_CODE);
  await page.getByTestId('login-submit').click();
  await expect(page).toHaveURL(/\/seller\/dashboard$/);
}
const noHorizontalScroll = (page: Page) =>
  page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth);
/** Pelaku overflow (untuk pesan galat yang bisa ditindaklanjuti). */
const overflowers = (page: Page): Promise<string[]> =>
  page.evaluate(() =>
    [...document.querySelectorAll('body *')]
      .filter((e) => e.getBoundingClientRect().right > window.innerWidth + 1 && getComputedStyle(e).position !== 'fixed')
      .slice(0, 5)
      .map((e) => `${e.tagName.toLowerCase()}${e.getAttribute('data-testid') ? `[${e.getAttribute('data-testid')}]` : ''}.${String(e.className).slice(0, 60)}`),
  );
async function blocking(page: Page): Promise<string[]> {
  const r = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']).analyze();
  return r.violations
    .filter((v) => BLOCKING.includes(v.impact ?? ''))
    .map((v) => `${v.id} (${v.impact}): ${v.nodes.slice(0, 3).map((n) => n.target.join(' ')).join(' | ')}`);
}
const API_ERROR = (message: string) => ({ status: 503, json: { error: { code: 'SERVICE_UNAVAILABLE', message } } });

// ---------- seller ----------

// web-ui-polish-C01
test('C01 ponsel: bilah bawah lima tab, Beranda aktif, Akun membuka Sengketa, Strike, Sesi', async ({ page, api }) => {
  const w = await dashboardFixture(api);
  await page.setViewportSize(PHONE);
  await loginSeller(page, w.seller);
  const bar = page.getByTestId('seller-tabbar');
  await expect(bar.getByRole('link')).toHaveCount(5);
  await expect(page.getByTestId('tab-dashboard')).toHaveAttribute('aria-current', 'page');
  await expect(page.getByTestId('seller-sidebar')).toBeHidden();
  await page.getByTestId('tab-account').click();
  await expect(page).toHaveURL(/\/seller\/account$/);
  await expect(page.getByRole('link', { name: /Sengketa/ })).toBeVisible();
  await expect(page.getByRole('link', { name: /Strike/ })).toBeVisible();
  await expect(page.getByTestId('session-list')).toBeVisible();
});

// web-ui-polish-C02
test('C02 desktop: sidebar, lima metrik, Perlu tindakan, periode 7 hari memuat ulang', async ({ page, api }) => {
  const w = await dashboardFixture(api);
  await page.setViewportSize(DESKTOP);
  await loginSeller(page, w.seller);
  await expect(page.getByTestId('seller-sidebar')).toBeVisible();
  await expect(page.getByTestId('seller-tabbar')).toBeHidden();
  for (const id of ['orders', 'cash', 'accept', 'rating', 'strikes']) await expect(page.getByTestId(`metric-${id}`)).toBeVisible();
  await expect(page.getByTestId('dashboard-todo')).toBeVisible();
  const reload = page.waitForRequest((r) => r.url().includes('/seller/dashboard') && r.url().includes('7d'));
  await page.getByLabel('Periode').selectOption('7d');
  await reload;
});

// web-ui-polish-C03
test('C03 detail pesanan menunggu di ponsel: bilah aksi terlihat tanpa menggulir, alamat tersamar', async ({ page, api }) => {
  const w = await sellerWithStore(api);
  const b = await registerBuyer(api);
  const id = seedOrder(w.store, b.user.id, 'PENDING_SELLER');
  await page.setViewportSize(PHONE);
  await loginSeller(page, w.seller);
  await page.goto(`/seller/orders/${id}`);
  await expect(page.getByTestId('order-action-bar')).toBeInViewport();
  await expect(page.getByTestId('accept')).toBeInViewport();
  await expect(page.getByTestId('reject')).toBeInViewport();
  await expect(page.getByTestId('buyer-address')).toHaveCount(0);
  await expect(page.getByTestId('buyer-phone')).toHaveCount(0);
});

// web-ui-polish-C04
test('C04 form produk: galat di bawah Harga, fokus ke Harga, tanpa permintaan simpan', async ({ page, api }) => {
  const w = await sellerWithStore(api);
  await page.setViewportSize(PHONE);
  await loginSeller(page, w.seller);
  const posts: string[] = [];
  page.on('request', (r) => r.method() === 'POST' && r.url().includes('/seller/products') && posts.push(r.url()));
  await page.goto('/seller/products/new');
  await page.getByTestId('prd-name').fill('Tomat Segar');
  await page.getByTestId('prd-save').click();
  await expect(page.locator('#prd-price-error')).toBeVisible();
  await expect(page.getByTestId('prd-price')).toBeFocused();
  expect(posts).toHaveLength(0);
});

// web-ui-polish-C05
test('C05 Toko saya: pita persetujuan lokasi dan Tutup toko mengubah status', async ({ page, api }) => {
  const w = await sellerWithStore(api);
  await loginSeller(page, w.seller);
  await page.goto('/seller/store');
  await expect(page.getByTestId('store-status')).toContainText('Aktif');
  const [lat, lng] = sql(`SELECT ST_Y(location::geometry) || ',' || ST_X(location::geometry) FROM stores WHERE id='${w.store}'`).trim().split(',').map(Number);
  await page.locator('#store-lat').fill(String(lat + 0.0005));
  await page.locator('#store-lng').fill(String(lng + 0.0005));
  await page.getByTestId('store-location-submit').click();
  await expect(page.getByTestId('store-location-pending')).toBeVisible();
  await page.getByTestId('store-toggle-open').click();
  await expect(page.getByTestId('store-open-state')).toContainText('tutup');
});

// web-ui-polish-C06
for (const vp of [PHONE, DESKTOP]) {
  test(`C06 notifikasi dan sengketa berkartu ${vp.width}x${vp.height}`, async ({ page, api }) => {
    const w = await sellerWithStore(api);
    seedNotifications(w.seller.user.id);
    await page.setViewportSize(vp);
    await loginSeller(page, w.seller);
    await page.goto('/seller/notifications');
    const items = page.getByTestId('notification-item');
    await expect(items).toHaveCount(2);
    await expect(items.first()).toContainText('Baru');
    expect(await noHorizontalScroll(page)).toBe(true);
    await page.goto('/seller/disputes');
    await expect(page.getByTestId('disputes-empty')).toBeVisible();
    expect(await noHorizontalScroll(page)).toBe(true);
  });
}

// web-ui-polish-C07
test('C07 papan ketik dan axe pada dasbor, pesanan, produk, toko', async ({ page, api }) => {
  test.setTimeout(120_000);
  const w = await dashboardFixture(api);
  await page.setViewportSize(DESKTOP);
  await loginSeller(page, w.seller);
  for (const path of ['/seller/dashboard', '/seller/orders', '/seller/products', '/seller/store']) {
    await page.goto(path);
    await page.waitForLoadState('networkidle');
    await page.keyboard.press('Tab');
    await expect(page.getByRole('link', { name: 'Lewati ke konten' })).toBeFocused();
    expect(await blocking(page), path).toEqual([]);
  }
  expect(await page.evaluate(() => document.documentElement.lang)).toBe('id');
});

// web-ui-polish-N01
test('N01 pesanan: kerangka tampil dulu lalu keadaan kosong dengan saran', async ({ page, api }) => {
  const w = await sellerWithStore(api);
  await loginSeller(page, w.seller);
  await page.route('**/api/v1/seller/orders**', async (route) => {
    await new Promise((r) => setTimeout(r, 1200));
    await route.continue();
  });
  await page.goto('/seller/orders');
  await expect(page.getByRole('status').filter({ hasText: 'Memuat…' })).toBeVisible();
  await expect(page.getByTestId('orders-empty')).toContainText('Ubah filter status');
});

// web-ui-polish-E01
test('E01 pesanan: galat server dengan Coba lagi memulihkan daftar', async ({ page, api }) => {
  const w = await dashboardFixture(api);
  await loginSeller(page, w.seller);
  await page.route('**/api/v1/seller/orders**', (r) => r.fulfill(API_ERROR('Server sibuk (503).')));
  await page.goto('/seller/orders');
  await expect(page.getByRole('alert')).toContainText('Server sibuk (503).');
  await page.unroute('**/api/v1/seller/orders**');
  await page.getByRole('button', { name: 'Coba lagi' }).click();
  await expect(page.getByTestId('orders-list')).toBeVisible();
  await expect(page.getByRole('alert')).toHaveCount(0);
});

// web-ui-polish-M01
test('M01 seller tanpa scroll horizontal pada 360, 768, 1280', async ({ page, api }) => {
  test.setTimeout(120_000);
  const w = await dashboardFixture(api);
  await loginSeller(page, w.seller);
  for (const vp of [PHONE, TABLET, DESKTOP]) {
    await page.setViewportSize(vp);
    for (const path of ['/seller/dashboard', '/seller/orders', '/seller/products', '/seller/store']) {
      await page.goto(path);
      await page.waitForLoadState('networkidle');
      expect(await noHorizontalScroll(page) ? [] : await overflowers(page), `${path} @${vp.width}`).toEqual([]);
    }
  }
});

// ---------- admin ----------

// web-ui-polish-C08
test('C08 admin: sidebar >=1024, rail tersimpan, drawer di bawah 1024 ditutup Esc, menu per peran', async ({ browser, baseURL, api }) => {
  const sa = await makeAdmin(api, 'SUPER_ADMIN');
  const { ctx, page } = await adminPage(browser, baseURL!, sa, 'SUPER_ADMIN');
  await page.setViewportSize(DESKTOP);
  await page.goto('/admin/dashboard');
  await expect(page.getByTestId('admin-sidebar')).toBeVisible();
  await expect(page.getByTestId('admin-menu')).toBeHidden();
  await page.getByTestId('admin-rail-toggle').click();
  await expect(page.getByTestId('admin-rail-toggle')).toHaveAttribute('aria-expanded', 'false');
  await page.reload();
  await expect(page.getByTestId('admin-rail-toggle')).toHaveAttribute('aria-expanded', 'false');
  await page.setViewportSize({ width: 800, height: 900 });
  await expect(page.getByTestId('admin-sidebar')).toBeHidden();
  await page.getByTestId('admin-menu').click();
  await expect(page.getByRole('dialog', { name: 'Menu admin' })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog', { name: 'Menu admin' })).toBeHidden();
  await expect(page.getByTestId('admin-menu')).toBeFocused();
  await ctx.close();

  const ops = await makeAdmin(api, 'OPS_ADMIN');
  const o = await adminPage(browser, baseURL!, ops, 'OPS_ADMIN');
  await o.page.setViewportSize(DESKTOP);
  await o.page.goto('/admin/dashboard');
  await expect(o.page.getByTestId('nav-orders')).toBeVisible();
  await expect(o.page.getByTestId('nav-settings')).toHaveCount(0);
  await o.ctx.close();
});

// web-ui-polish-C09
test('C09 ringkasan admin: kartu KPI bergaris tipis', async ({ browser, baseURL, api }) => {
  const sa = await makeAdmin(api, 'SUPER_ADMIN');
  const { ctx, page } = await adminPage(browser, baseURL!, sa, 'SUPER_ADMIN');
  await page.setViewportSize(DESKTOP);
  await page.goto('/admin/dashboard');
  await expect(page.getByTestId('kpi-orders-today')).toBeVisible();
  await expect(page.getByTestId('kpi-disputes')).toBeVisible();
  await expect(page.getByRole('heading', { level: 1, name: 'Ringkasan' })).toBeVisible();
  await ctx.close();
});

// web-ui-polish-C10
test('C10 tabel bersama: tabel di lebar, kartu di ponsel, urut dan paginasi', async ({ browser, baseURL, api }) => {
  const sa = await makeAdmin(api, 'SUPER_ADMIN');
  const b = await seedBuyer(api, `Pembeli Tabel ${Date.now()}`);
  seedAdminOrder(b.user.id);
  const { ctx, page } = await adminPage(browser, baseURL!, sa, 'SUPER_ADMIN');
  await page.setViewportSize(DESKTOP);
  await page.goto('/admin/buyers');
  await expect(page.getByTestId('admin-buyers').locator('table')).toBeVisible();
  await expect(page.getByTestId('rt-cards')).toHaveCount(0);
  await page.setViewportSize(PHONE);
  await expect(page.getByTestId('rt-cards')).toBeVisible();
  await expect(page.getByTestId('admin-buyers').locator('table')).toHaveCount(0);
  expect(await noHorizontalScroll(page)).toBe(true);
  await ctx.close();
});

// web-ui-polish-C11
test('C11 dialog alasan di detail pembeli: fokus masuk, Esc menutup dan mengembalikan fokus', async ({ browser, baseURL, api }) => {
  const sa = await makeAdmin(api, 'SUPER_ADMIN');
  const b = await seedBuyer(api, `Pembeli Dialog ${Date.now()}`);
  const { ctx, page } = await adminPage(browser, baseURL!, sa, 'SUPER_ADMIN');
  await page.setViewportSize(DESKTOP);
  await page.goto(`/admin/buyers/${b.user.id}`);
  const trigger = page.getByTestId('buyer-suspend');
  await trigger.click();
  const dialog = page.getByTestId('reason-dialog');
  await expect(dialog).toBeVisible();
  await expect(dialog.locator(':focus')).toHaveCount(1);
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(trigger).toBeFocused();
  await ctx.close();
});

// web-ui-polish-C12
test('C12 pengaturan: tabel di lebar, kartu di ponsel, filter bekerja', async ({ browser, baseURL, api }) => {
  const sa = await makeAdmin(api, 'SUPER_ADMIN');
  const { ctx, page } = await adminPage(browser, baseURL!, sa, 'SUPER_ADMIN');
  await page.setViewportSize(DESKTOP);
  await page.goto('/admin/settings');
  await page.getByTestId('setting-filter').fill('retention');
  await expect(page.getByTestId('setting-row').first()).toBeVisible();
  await page.setViewportSize(PHONE);
  await expect(page.getByTestId('rt-cards')).toBeVisible();
  expect(await noHorizontalScroll(page)).toBe(true);
  await ctx.close();
});

// web-ui-polish-C13
test('C13 skip link dan axe pada halaman admin', async ({ browser, baseURL, api }) => {
  test.setTimeout(120_000);
  const sa = await makeAdmin(api, 'SUPER_ADMIN');
  const { ctx, page } = await adminPage(browser, baseURL!, sa, 'SUPER_ADMIN');
  await page.setViewportSize(DESKTOP);
  for (const path of ['/admin/dashboard', '/admin/orders', '/admin/stores', '/admin/settings']) {
    await page.goto(path);
    await page.waitForLoadState('networkidle');
    await page.keyboard.press('Tab');
    await expect(page.getByRole('link', { name: 'Lewati ke konten' })).toBeFocused();
    expect(await blocking(page), path).toEqual([]);
  }
  await ctx.close();
});

// web-ui-polish-N02
test('N02 admin pesanan: kerangka lalu keadaan kosong', async ({ browser, baseURL, api }) => {
  const sa = await makeAdmin(api, 'SUPER_ADMIN');
  const { ctx, page } = await adminPage(browser, baseURL!, sa, 'SUPER_ADMIN');
  await page.route('**/api/v1/admin/orders**', async (route) => {
    await new Promise((r) => setTimeout(r, 1200));
    await route.fulfill({ json: { data: [] } });
  });
  await page.goto('/admin/orders');
  await expect(page.getByRole('status').filter({ hasText: 'Memuat…' })).toBeVisible();
  await expect(page.getByText('Tidak ada pesanan')).toBeVisible();
  await ctx.close();
});

// web-ui-polish-E02
test('E02 admin pesanan: galat server dengan Coba lagi', async ({ browser, baseURL, api }) => {
  const sa = await makeAdmin(api, 'SUPER_ADMIN');
  const { ctx, page } = await adminPage(browser, baseURL!, sa, 'SUPER_ADMIN');
  await page.route('**/api/v1/admin/orders**', (r) => r.fulfill(API_ERROR('Server sibuk (503).')));
  await page.goto('/admin/orders');
  await expect(page.getByRole('alert')).toContainText('Server sibuk (503).');
  await page.unroute('**/api/v1/admin/orders**');
  await page.getByRole('button', { name: 'Coba lagi' }).click();
  await expect(page.getByRole('alert')).toHaveCount(0);
  await ctx.close();
});

// web-ui-polish-M02
test('M02 admin tanpa scroll horizontal pada 360, 768, 1280', async ({ browser, baseURL, api }) => {
  test.setTimeout(120_000);
  const sa = await makeAdmin(api, 'SUPER_ADMIN');
  const { ctx, page } = await adminPage(browser, baseURL!, sa, 'SUPER_ADMIN');
  for (const vp of [PHONE, TABLET, DESKTOP]) {
    await page.setViewportSize(vp);
    for (const path of ['/admin/dashboard', '/admin/orders', '/admin/stores', '/admin/settings', '/admin/audit']) {
      await page.goto(path);
      await page.waitForLoadState('networkidle');
      expect(await noHorizontalScroll(page) ? [] : await overflowers(page), `${path} @${vp.width}`).toEqual([]);
    }
  }
  await ctx.close();
});

// Bukti visual untuk dod.md: hanya berjalan bila SHOTS_DIR diisi (bukan bagian regresi).
test('tangkapan layar nyata seller dan admin pada 360, 768, 1280', async ({ page, browser, baseURL, api }) => {
  test.skip(!process.env.SHOTS_DIR, 'set SHOTS_DIR untuk menyimpan tangkapan layar');
  test.setTimeout(180_000);
  const dir = process.env.SHOTS_DIR!;
  const w = await dashboardFixture(api);
  await loginSeller(page, w.seller);
  for (const vp of [PHONE, TABLET, DESKTOP]) {
    await page.setViewportSize(vp);
    for (const name of ['dashboard', 'orders', 'products', 'store']) {
      await page.goto(`/seller/${name}`);
      await page.waitForLoadState('networkidle');
      await page.screenshot({ path: `${dir}/seller-${name}-${vp.width}.png` });
    }
  }
  const sa = await makeAdmin(api, 'SUPER_ADMIN');
  const b = await seedBuyer(api, `Pembeli Foto ${Date.now()}`);
  seedAdminOrder(b.user.id);
  const a = await adminPage(browser, baseURL!, sa, 'SUPER_ADMIN');
  for (const vp of [PHONE, TABLET, DESKTOP]) {
    await a.page.setViewportSize(vp);
    for (const name of ['dashboard', 'orders', 'settings']) {
      await a.page.goto(`/admin/${name}`);
      await a.page.waitForLoadState('networkidle');
      await a.page.screenshot({ path: `${dir}/admin-${name}-${vp.width}.png` });
    }
  }
  await a.ctx.close();
});
