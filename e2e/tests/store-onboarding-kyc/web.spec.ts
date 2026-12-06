import { test as base, expect, request as pwRequest, type APIRequestContext, type Page } from '@playwright/test';
import { OTP_TEST_CODE, TEST_PASSWORD, makeAdmin, registerSeller, sql, uniqueIp, type Registered } from '../../support/api';
import { adminStorageState } from '../../support/auth';
import { createActiveStore, createStore, uniqueNik } from '../../support/stores';
import fs from 'node:fs';
import { jpeg } from '../../fixtures/media';

// Tes halaman web (project `chromium`); data dibuat lewat API, tiap skenario punya akun sendiri.
// `api`: konteks langsung ke API (baseURL project ini adalah web, yang menolak POST lintas situs tanpa form).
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

// store-onboarding-kyc-C04: ubah radius valid
test('C04 penjual mengubah radius dari halaman toko', async ({ page, api }) => {
  const admin = await makeAdmin(api, 'OPS_ADMIN');
  const s = await createActiveStore(api, admin);
  await loginSellerWeb(page, s.seller);
  await page.goto('/seller/store');
  await page.getByLabel('Meter').fill('2500');
  await page.getByTestId('store-radius-save').click();
  await expect(page.getByRole('status')).toHaveText('Radius disimpan.');
  expect(sql(`SELECT delivery_radius_m FROM stores WHERE id='${s.storeId}'`)).toBe('2500');
});

// store-onboarding-kyc-C05: toggle tutup
test('C05 penjual menutup toko; status efektif berubah menjadi tutup', async ({ page, api }) => {
  const admin = await makeAdmin(api, 'OPS_ADMIN');
  const s = await createActiveStore(api, admin);
  await loginSellerWeb(page, s.seller);
  await page.goto('/seller/store');
  await expect(page.getByTestId('store-open-state')).toHaveText('Toko sedang tutup.'); // toko baru disetujui: tutup
  await page.getByTestId('store-toggle-open').click();
  await expect(page.getByTestId('store-open-state')).toHaveText('Toko sedang buka.');
  expect(sql(`SELECT is_open_manual FROM stores WHERE id='${s.storeId}'`)).toBe('t');
  await page.getByTestId('store-toggle-open').click();
  await expect(page.getByTestId('store-open-state')).toHaveText('Toko sedang tutup.');
  expect(sql(`SELECT is_open_manual FROM stores WHERE id='${s.storeId}'`)).toBe('f');
});

// store-onboarding-kyc-N03 (web): selfie KTP kosong ditolak di langkah 3, tidak ada toko
test('N03 wizard web tanpa selfie KTP tidak lanjut dan tidak membuat toko', async ({ page, api }) => {
  const seller = await registerSeller(api);
  await loginSellerWeb(page, seller);
  await page.goto('/seller/register');
  await page.getByTestId('reg-name').fill('Warung Web');
  await page.getByLabel('Alamat').fill('Jl. Web 1');
  await page.getByTestId('reg-next').click();
  await page.getByLabel('Lintang').fill('-6.1865');
  await page.getByLabel('Bujur').fill('106.8341');
  await page.getByTestId('reg-next').click();
  await expect(page.getByTestId('reg-progress')).toContainText('Langkah 3 dari 4');
  await page.getByTestId('reg-nik').fill('3173010101900001');
  const img = { name: 'k.jpg', mimeType: 'image/jpeg', buffer: jpeg({ padTo: 40_000 }) };
  await page.getByLabel('Foto KTP').setInputFiles(img);
  await page.getByLabel('Foto depan toko').setInputFiles(img);
  await page.getByTestId('reg-next').click();
  await expect(page.getByText('Selfie dengan KTP wajib.')).toBeVisible();
  await expect(page.getByTestId('reg-progress')).toContainText('Langkah 3 dari 4');
  expect(sql(`SELECT count(*) FROM stores WHERE owner_id='${seller.user.id}'`)).toBe('0');
});

// store-onboarding-kyc-N08 (web): tolak tanpa alasan
test('N08 admin menolak toko tanpa alasan: pesan tampil, status tetap', async ({ browser, api, baseURL }) => {
  const admin = await makeAdmin(api, 'OPS_ADMIN');
  const s = await createStore(api);
  const { ctx, page } = await adminPage(browser, baseURL!, admin, 'OPS_ADMIN');
  await page.goto(`/admin/stores/${s.storeId}`);
  await page.getByTestId('decide-reject').click();
  await expect(page.getByText('Alasan wajib diisi.')).toBeVisible();
  expect(sql(`SELECT status FROM stores WHERE id='${s.storeId}'`)).toBe('PENDING_REVIEW');
  await ctx.close();
});

// store-onboarding-kyc-M03 (web): SUPPORT_VIEWER tanpa tombol keputusan
test('M03 SUPPORT_VIEWER hanya melihat toko tanpa tombol keputusan', async ({ browser, api, baseURL }) => {
  const viewer = await makeAdmin(api, 'SUPPORT_VIEWER');
  const s = await createStore(api);
  const { ctx, page } = await adminPage(browser, baseURL!, viewer, 'SUPPORT_VIEWER');
  await page.goto(`/admin/stores/${s.storeId}`);
  await expect(page.getByTestId('read-only')).toBeVisible();
  await expect(page.getByTestId('decide-approve')).toHaveCount(0);
  await expect(page.getByTestId('decide-reject')).toHaveCount(0);
  await ctx.close();
});

/** Isi wizard 4 langkah sampai terkirim; halaman sudah di /seller/register. */
async function fillWizard(page: Page, name: string, nik: string) {
  await page.getByTestId('reg-name').fill(name);
  await page.getByLabel('Alamat').fill('Jl. Web 1');
  await page.getByTestId('reg-next').click();
  await page.getByLabel('Lintang').fill('-6.1865');
  await page.getByLabel('Bujur').fill('106.8341');
  await page.getByTestId('reg-next').click();
  await expect(page.getByTestId('reg-progress')).toContainText('Langkah 3 dari 4');
  await page.getByTestId('reg-nik').fill(nik);
  const img = { name: 'k.jpg', mimeType: 'image/jpeg', buffer: jpeg({ padTo: 40_000 }) };
  await page.getByLabel('Foto KTP').setInputFiles(img);
  await page.getByLabel('Selfie dengan KTP').setInputFiles(img);
  await page.getByLabel('Foto depan toko').setInputFiles(img);
  await page.getByTestId('reg-next').click();
  await expect(page.getByTestId('reg-progress')).toContainText('Langkah 4 dari 4');
  await page.getByLabel('Saya menyetujui syarat kemitraan.').check();
  await page.getByTestId('reg-next').click();
  await expect(page).toHaveURL(/\/seller\/store$/);
}

// store-onboarding-kyc-C01 (web): audience web tidak punya Play Integrity (A43), titik toko tetap dinilai server
test('C01 wizard web selesai: toko PENDING_REVIEW', async ({ page, api }) => {
  const seller = await registerSeller(api);
  await loginSellerWeb(page, seller);
  await page.goto('/seller/register');
  await fillWizard(page, 'Warung Wizard Web', uniqueNik());
  await expect(page.getByTestId('store-pending')).toBeVisible();
  expect(sql(`SELECT status FROM stores WHERE owner_id='${seller.user.id}'`)).toBe('PENDING_REVIEW');
});

// store-onboarding-kyc-E06 (web): ditolak, perbaiki, kirim ulang; alasan lama tetap di audit log
test('E06 penjual REJECTED memperbaiki dan mengirim ulang', async ({ page, api }) => {
  const admin = await makeAdmin(api, 'OPS_ADMIN');
  const s = await createStore(api);
  const res = await api.post(`/api/v1/admin/stores/${s.storeId}/reject`, {
    headers: admin.session,
    data: { reason: 'Foto KTP buram' },
  });
  expect(res.status(), await res.text()).toBe(200);
  await loginSellerWeb(page, s.seller);
  await page.goto('/seller/store');
  await expect(page.getByTestId('store-reason')).toContainText('Foto KTP buram');
  await page.getByTestId('store-resubmit').click();
  await expect(page).toHaveURL(/\/seller\/register$/);
  await fillWizard(page, 'Warung Diperbaiki', uniqueNik());
  await expect(page.getByTestId('store-pending')).toBeVisible();
  expect(sql(`SELECT status FROM stores WHERE id='${s.storeId}'`)).toBe('PENDING_REVIEW');
  expect(sql(`SELECT name FROM stores WHERE id='${s.storeId}'`)).toBe('Warung Diperbaiki');
  expect(sql(`SELECT count(*) FROM admin_audit_logs WHERE target_id='${s.storeId}' AND reason='Foto KTP buram'`)).toBe('1');
});

// store-onboarding-kyc-C06 (web): ongkir bertingkat disimpan dari halaman toko
test('C06 ongkir bertingkat disimpan dari web', async ({ page, api }) => {
  const admin = await makeAdmin(api, 'OPS_ADMIN');
  const s = await createActiveStore(api, admin);
  await loginSellerWeb(page, s.seller);
  await page.goto('/seller/store');
  await page.getByLabel('Jenis tarif').selectOption('TIERED');
  await page.getByLabel('Sampai (meter)').fill('1000');
  await page.getByLabel('Tarif (Rupiah)').fill('3000');
  await page.getByTestId('store-fee-add-tier').click();
  await page.getByLabel('Sampai (meter)').nth(1).fill('2500');
  await page.getByLabel('Tarif (Rupiah)').nth(1).fill('6000');
  await page.getByTestId('store-fee-save').click();
  await expect(page.getByRole('status')).toHaveText('Ongkir disimpan.');
  expect(sql(`SELECT fee_mode FROM stores WHERE id='${s.storeId}'`)).toBe('TIERED');
  expect(sql(`SELECT fee_tiers::text FROM stores WHERE id='${s.storeId}'`)).toBe('[{"fee": 3000, "up_to_m": 1000}, {"fee": 6000, "up_to_m": 2500}]');
});
