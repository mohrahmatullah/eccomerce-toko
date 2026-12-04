import { test, expect, adminStorageState, isSignedIn, tokenStorageState } from '../../support/auth';
import fs from 'node:fs';

// Fixture 7.1: aktor unik per skenario dan berkas storageState terbentuk.
test('fixture membuat pembeli, penjual, dan admin unik yang sesinya aktif', async ({ request, buyer, seller, admin }) => {
  expect(buyer.user.role).toBe('BUYER');
  expect(seller.user.role).toBe('SELLER');
  expect(new Set([buyer.user.id, seller.user.id, admin.id]).size).toBe(3);
  expect(await isSignedIn(request, buyer.auth)).toBe(true);
  expect(await isSignedIn(request, seller.auth)).toBe(true);
  expect(await isSignedIn(request, admin.session)).toBe(true);
});

test('storageState admin dan token berisi kredensial yang benar', async ({ admin, buyer }) => {
  const a = JSON.parse(fs.readFileSync(adminStorageState(admin), 'utf8'));
  expect(a.cookies.map((c: { name: string }) => c.name).sort()).toEqual(['ddk_admin', 'ddk_csrf']);
  expect(a.cookies.find((c: { name: string; httpOnly: boolean }) => c.name === 'ddk_admin').httpOnly).toBe(true);
  const b = JSON.parse(fs.readFileSync(tokenStorageState(buyer, 'http://127.0.0.1:3000'), 'utf8'));
  expect(JSON.parse(b.origins[0].localStorage[0].value).access_token).toBe(buyer.access_token);
});
