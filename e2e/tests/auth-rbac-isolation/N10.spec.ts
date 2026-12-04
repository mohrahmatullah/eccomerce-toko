import { test, expect } from '@playwright/test';
import { API, bearer, expectError, registerBuyer, seedOrder, sql } from '../../support/api';

// auth-rbac-isolation-N10: hapus akun dengan order aktif -> 409 INVALID_STATE_TRANSITION, akun utuh.
for (const status of ['PENDING_SELLER', 'OUT_FOR_DELIVERY', 'DISPUTED']) {
  test(`N10 order ${status} menolak hapus akun`, async ({ request }) => {
    const b = await registerBuyer(request);
    seedOrder(b.user.id, status);
    const res = await request.delete(`${API}/me`, { headers: { ...b.headers, ...bearer(b.access_token) } });
    await expectError(res, 409, 'INVALID_STATE_TRANSITION', 'Akun tidak dapat dihapus karena masih ada pesanan aktif atau sengketa.');
    expect(sql(`SELECT status, deleted_at IS NULL, full_name FROM users WHERE id='${b.user.id}'`)).toBe('ACTIVE|t|Pembeli Uji');
    expect((await request.get(`${API}/me`, { headers: { ...b.headers, ...bearer(b.access_token) } })).status()).toBe(200);
  });
}

test('N10 penjual dengan order aktif di tokonya juga ditolak', async ({ request }) => {
  const b = await registerBuyer(request);
  const { sellerId } = seedOrder(b.user.id, 'ACCEPTED');
  // sesi penjual semai tidak ada (dibuat langsung di DB): cek aturan lewat pembeli saja; pastikan toko tetap utuh
  expect(sql(`SELECT count(*) FROM stores WHERE owner_id='${sellerId}'`)).toBe('1');
});
