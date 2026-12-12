import { test as base, expect, request as pwRequest, type APIRequestContext, type Page } from '@playwright/test';
import { OTP_TEST_CODE, TEST_PASSWORD, makeAdmin, sql, uniqueIp, type Registered } from '../../support/api';
import { adminStorageState } from '../../support/auth';
import { createActiveStore } from '../../support/stores';
import { createCategory, createProduct } from '../../support/products';
import { jpeg } from '../../fixtures/media';
import fs from 'node:fs';

// Tes halaman web (project `chromium`); data dibuat lewat API, tiap skenario punya akun sendiri.
const test = base.extend<{ api: APIRequestContext }>({
  api: async ({}, use) => {
    const ctx = await pwRequest.newContext({ baseURL: process.env.E2E_API_URL ?? 'http://127.0.0.1:8080' });
    await use(ctx);
    await ctx.dispose();
  },
});
test.beforeEach(({ context }) => context.setExtraHTTPHeaders({ 'X-Forwarded-For': uniqueIp() }));

/** Penjual yang sama masuk di web: perangkat peramban baru meminta OTP. */
async function loginSellerWeb(page: Page, seller: Registered) {
  await page.goto('/seller/login');
  await page.getByTestId('login-phone').fill(seller.phone);
  await page.getByTestId('login-password').fill(TEST_PASSWORD);
  await page.getByTestId('login-submit').click();
  await page.getByTestId('login-otp').fill(OTP_TEST_CODE);
  await page.getByTestId('login-submit').click();
  await expect(page).toHaveURL(/\/seller\/dashboard$/);
}

/** Konteks admin: cookie sesi dari fixture + peran di localStorage (dipakai UI untuk menampilkan tombol). */
async function adminPage(
  browser: import('@playwright/test').Browser,
  baseURL: string,
  admin: Parameters<typeof adminStorageState>[0],
  role: string,
) {
  const state = JSON.parse(fs.readFileSync(adminStorageState(admin, new URL(baseURL).hostname), 'utf8'));
  state.origins = [{ origin: new URL(baseURL).origin, localStorage: [{ name: 'ddk_admin_role', value: role }] }];
  const ctx = await browser.newContext({
    baseURL,
    storageState: state,
    extraHTTPHeaders: { 'X-Forwarded-For': uniqueIp() },
  });
  return { ctx, page: await ctx.newPage() };
}


async function sellerWithCategory(api: APIRequestContext) {
  const admin = await makeAdmin(api, 'OPS_ADMIN');
  const store = await createActiveStore(api, admin);
  const category_id = await createCategory(api, admin);
  return { admin, store, category_id };
}

// catalog-products-C01
test('C01 penjual mengisi form produk dan produk muncul di daftar', async ({ page, api }) => {
  const { store, category_id } = await sellerWithCategory(api);
  await loginSellerWeb(page, store.seller);
  await page.goto('/seller/products/new');
  await page.getByTestId('prd-name').fill('Tomat Web');
  await page.getByLabel('Kategori').selectOption(category_id);
  await page.getByTestId('prd-price').fill('12000');
  await page.getByTestId('prd-stock').fill('10');
  await page.getByTestId('prd-photo').setInputFiles({ name: 'foto.jpg', mimeType: 'image/jpeg', buffer: jpeg({ padTo: 30_000 }) });
  await expect(page.getByText('Foto produk (1/5)')).toBeVisible();
  await page.getByTestId('prd-save').click();
  await expect(page).toHaveURL(/\/seller\/products$/);
  await expect(page.getByTestId('prd-item').filter({ hasText: 'Tomat Web' })).toBeVisible();
  expect(sql(`SELECT status FROM products WHERE store_id='${store.storeId}' AND name='Tomat Web'`)).toBe('ACTIVE');
});

// catalog-products-C03
test('C03 cari produk dan ubah stok inline menjadi 20', async ({ page, api }) => {
  const { store, category_id } = await sellerWithCategory(api);
  await createProduct(api, store, { category_id, name: 'Bayam Hijau', stock: 3 });
  await createProduct(api, store, { category_id, name: 'Wortel Manis', stock: 3 });
  await loginSellerWeb(page, store.seller);
  await page.goto('/seller/products');
  await expect(page.getByTestId('prd-item')).toHaveCount(2); // muat awal selesai sebelum mencari
  await page.getByTestId('prd-search').fill('Bayam');
  await page.getByRole('button', { name: 'Cari' }).click();
  const item = page.getByTestId('prd-item');
  await expect(item).toHaveCount(1);
  await item.getByTestId('prd-stock-inline').fill('20');
  await item.getByTestId('prd-stock-save').click();
  await expect.poll(() => sql(`SELECT stock::float8 FROM products WHERE store_id='${store.storeId}' AND name='Bayam Hijau'`)).toBe('20');
});

// catalog-products-C04
test('C04 pilih 3 produk lalu nonaktifkan sekaligus', async ({ page, api }) => {
  const { store, category_id } = await sellerWithCategory(api);
  for (const n of ['Satu', 'Dua', 'Tiga']) await createProduct(api, store, { category_id, name: `Produk ${n}` });
  await loginSellerWeb(page, store.seller);
  await page.goto('/seller/products');
  await expect(page.getByTestId('prd-item')).toHaveCount(3);
  for (const box of await page.getByRole('checkbox').all()) await box.check();
  await page.getByTestId('prd-bulk-off').click();
  await expect.poll(() => sql(`SELECT count(*) FROM products WHERE store_id='${store.storeId}' AND status='INACTIVE'`)).toBe('3');
});

// catalog-products-E03
test('E03 stok 0: produk dilacak tampil Habis, tidak dilacak tetap tersedia', async ({ page, api }) => {
  const { store, category_id } = await sellerWithCategory(api);
  await createProduct(api, store, { category_id, name: 'Cabai Habis', stock: 0, track_stock: true });
  await createProduct(api, store, { category_id, name: 'Air Bebas', stock: 0, track_stock: false });
  await loginSellerWeb(page, store.seller);
  await page.goto('/seller/products');
  await expect(page.getByTestId('prd-item').filter({ hasText: 'Cabai Habis' }).getByTestId('status-badge')).toHaveText('Habis');
  const free = page.getByTestId('prd-item').filter({ hasText: 'Air Bebas' });
  await expect(free.getByTestId('status-badge')).toHaveText('Aktif');
});

// catalog-products-C05
test('C05 OPS_ADMIN menambah subkategori dan tampil di pohon', async ({ browser, api, baseURL }) => {
  const admin = await makeAdmin(api, 'OPS_ADMIN');
  const parent = await createCategory(api, admin, { name: 'Induk Uji Web' });
  const { ctx, page } = await adminPage(browser, baseURL!, admin, 'OPS_ADMIN');
  await page.goto('/admin/categories');
  await page.getByTestId('cat-name').fill('Anak Uji Web');
  await page.getByLabel('Induk').selectOption(parent);
  await page.getByTestId('cat-add').click();
  await expect(page.getByTestId('cat-row').filter({ hasText: 'Anak Uji Web' })).toBeVisible();
  expect(sql(`SELECT parent_id='${parent}' FROM categories WHERE name='Anak Uji Web'`)).toBe('t');
  await ctx.close();
});

// catalog-products-M03
// Diperbarui 2026-12-12 (A103): admin-console Gate 0 membatasi Kategori ke SUPER+OPS, jadi SUPPORT_VIEWER ditolak, bukan read-only.
test('M03 SUPPORT_VIEWER ditolak di halaman kategori (tanpa tombol tambah)', async ({ browser, api, baseURL }) => {
  const viewer = await makeAdmin(api, 'SUPPORT_VIEWER');
  const { ctx, page } = await adminPage(browser, baseURL!, viewer, 'SUPPORT_VIEWER');
  await page.goto('/admin/categories');
  await expect(page.getByRole('heading', { name: 'Akses ditolak' })).toBeVisible();
  await expect(page.getByTestId('cat-add')).toHaveCount(0);
  await ctx.close();
});
