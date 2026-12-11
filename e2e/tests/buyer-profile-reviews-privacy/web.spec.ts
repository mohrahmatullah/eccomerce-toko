import { test as base, expect, request as pwRequest, type APIRequestContext, type Browser } from '@playwright/test';
import fs from 'node:fs';
import { API, makeAdmin, uniqueIp } from '../../support/api';
import { adminStorageState } from '../../support/auth';
import { delivered, deliveredIn, reviewed, storeRating } from '../../fixtures/privacy';

const test = base.extend<{ api: APIRequestContext }>({
  api: async ({}, use) => {
    const ctx = await pwRequest.newContext({ baseURL: process.env.E2E_API_URL ?? 'http://127.0.0.1:8080' });
    await use(ctx);
    await ctx.dispose();
  },
});

async function adminPage(browser: Browser, baseURL: string, admin: Parameters<typeof adminStorageState>[0], role: string) {
  const state = JSON.parse(fs.readFileSync(adminStorageState(admin, new URL(baseURL).hostname), 'utf8'));
  state.origins = [{ origin: new URL(baseURL).origin, localStorage: [{ name: 'ddk_admin_role', value: role }] }];
  const ctx = await browser.newContext({ baseURL, storageState: state, extraHTTPHeaders: { 'X-Forwarded-For': uniqueIp() } });
  return { ctx, page: await ctx.newPage() };
}

// buyer-profile-reviews-privacy-C04
test('C04 OPS_ADMIN menyembunyikan satu dari dua ulasan; rating dihitung ulang', async ({ browser, baseURL, api }) => {
  const d1 = await delivered(api);
  const d2 = await deliveredIn(api, d1.w);
  await reviewed(api, d1, 5, 'Mantap sekali');
  await reviewed(api, d2, 3, 'Biasa saja');
  expect(storeRating(d1.w.store)).toEqual({ avg: '4.00', count: 2 });
  const ops = await makeAdmin(api, 'OPS_ADMIN');
  const { ctx, page } = await adminPage(browser, baseURL!, ops, 'OPS_ADMIN');
  await page.goto(`/admin/reviews?store_id=${d1.w.store}`);
  await expect(page.getByTestId('review-row')).toHaveCount(2);
  const row = page.getByTestId('review-row').filter({ hasText: 'Mantap sekali' });
  await row.getByTestId('review-hide').click();
  await row.getByLabel('Alasan').fill('Kata kasar');
  await row.getByTestId('review-hide-confirm').click();
  await expect(row.getByTestId('review-status')).toContainText('Tersembunyi');
  expect(storeRating(d1.w.store)).toEqual({ avg: '3.00', count: 1 });
  await ctx.close();
});

// buyer-profile-reviews-privacy-M02
test('M02 DISPUTE_MEDIATOR ditolak di halaman dan API; ulasan tidak berubah', async ({ browser, baseURL, api }) => {
  const d = await delivered(api);
  const id = await reviewed(api, d, 4, 'Cukup');
  const md = await makeAdmin(api, 'DISPUTE_MEDIATOR');
  const { ctx, page } = await adminPage(browser, baseURL!, md, 'DISPUTE_MEDIATOR');
  await page.goto(`/admin/reviews?store_id=${d.w.store}`);
  await expect(page.getByRole('alert')).toContainText('Anda tidak memiliki izin untuk tindakan ini.');
  await expect(page.getByTestId('review-hide')).toHaveCount(0);
  const r = await api.post(`${API}/admin/reviews/${id}/hide`, { headers: md.session, data: {} });
  expect(r.status()).toBe(403);
  expect((await r.json()).error.code).toBe('FORBIDDEN_ROLE');
  expect(storeRating(d.w.store)).toEqual({ avg: '4.00', count: 1 });
  await ctx.close();
});
