import { expect } from '@playwright/test';
import { API, clientHeaders, expectError, makeAdmin, registerBuyer } from '../../support/api';
import { seedBuyer, seedOrder, sql, test } from '../../fixtures/admin';

const csvLines = async (r: { text(): Promise<string> }) => (await r.text()).split('\r\n');

// admin-console-E03
test('E03 rollback key tanpa riwayat -> 404 NOT_FOUND', async ({ api }) => {
  const a = await makeAdmin(api, 'SUPER_ADMIN');
  const key = sql(`SELECT key FROM system_settings WHERE key NOT IN (SELECT key FROM system_settings_history) LIMIT 1`);
  test.skip(!key, 'semua key sudah punya riwayat');
  await api.post(`${API}/auth/admin/reauth`, { headers: a.session, data: { password: a.password } });
  await expectError(await api.post(`${API}/admin/settings/${key}/rollback`, { headers: a.session, data: {} }), 404, 'NOT_FOUND');
});

// admin-console-E04
test('E04 orders.csv: nama pembeli berawalan "=" ditulis dengan awalan apostrof', async ({ api }) => {
  const ops = await makeAdmin(api, 'OPS_ADMIN');
  const b = await seedBuyer(api, '=HYPERLINK("http://x")');
  seedOrder(b.user.id);
  const r = await api.get(`${API}/admin/reports/orders.csv`, { headers: ops.session });
  expect(r.status(), await r.text()).toBe(200);
  expect(r.headers()['content-type']).toContain('text/csv');
  const lines = await csvLines(r);
  expect(lines[0]).toBe('kode_pesanan,dibuat,status,toko,pembeli,subtotal,ongkir,total');
  const row = lines.find((l) => l.includes('HYPERLINK'));
  expect(row, 'baris pembeli uji').toBeTruthy();
  expect(row).toContain(`"'=HYPERLINK(""http://x"")"`);
  expect(row).not.toMatch(/,=HYPERLINK/);
  expect(Number(sql(`SELECT count(*) FROM admin_audit_logs WHERE admin_id='${ops.id}' AND action='REPORT_EXPORT'`))).toBe(1);
});

// admin-console-M04
test('M04 SUPPORT_VIEWER memanggil suspend langsung -> 403 FORBIDDEN_ROLE, status tetap', async ({ api }) => {
  const sv = await makeAdmin(api, 'SUPPORT_VIEWER');
  const b = await registerBuyer(api);
  await expectError(
    await api.post(`${API}/admin/users/${b.user.id}/suspend`, { headers: sv.session, data: { reason: 'iseng' } }),
    403,
    'FORBIDDEN_ROLE',
  );
  expect(sql(`SELECT status FROM users WHERE id='${b.user.id}'`)).toBe('ACTIVE');
  expect(Number(sql(`SELECT count(*) FROM admin_audit_logs WHERE target_id='${b.user.id}'`))).toBe(0);
});

// admin-console-M05
test('M05 token pembeli ke summary -> 403 AUDIENCE_MISMATCH', async ({ api }) => {
  const b = await registerBuyer(api);
  const r = await api.get(`${API}/admin/dashboard/summary`, { headers: { ...b.headers, Authorization: `Bearer ${b.access_token}` } });
  await expectError(r, 403, 'AUDIENCE_MISMATCH');
});

// admin-console-M06
test('M06 PUT setting tanpa CSRF -> 403 CSRF_INVALID, nilai tetap', async ({ api }) => {
  const a = await makeAdmin(api, 'SUPER_ADMIN');
  const before = sql(`SELECT value FROM system_settings WHERE key='retention_kyc_months'`);
  const { 'X-CSRF-Token': _x, ...noCsrf } = a.session;
  await expectError(
    await api.put(`${API}/admin/settings/retention_kyc_months`, { headers: noCsrf, data: { value: 77 } }),
    403,
    'CSRF_INVALID',
  );
  expect(sql(`SELECT value FROM system_settings WHERE key='retention_kyc_months'`)).toBe(before);
});

// admin-console-N03 (mekanisme re-auth yang ada: password, 401 UNAUTHENTICATED; frd-review A77)
test('N03 PUT setting tanpa re-auth -> 401, nilai tetap', async ({ api }) => {
  const a = await makeAdmin(api, 'SUPER_ADMIN');
  sql(`UPDATE users SET reauth_at = now() - interval '1 day' WHERE id='${a.id}'`);
  const before = sql(`SELECT value FROM system_settings WHERE key='retention_kyc_months'`);
  await expectError(
    await api.put(`${API}/admin/settings/retention_kyc_months`, { headers: a.session, data: { value: 77 } }),
    401,
    'UNAUTHENTICATED',
    'Autentikasi ulang diperlukan.',
  );
  expect(sql(`SELECT value FROM system_settings WHERE key='retention_kyc_months'`)).toBe(before);
});

// admin-console-C09 (bagian publik) dan N06 (sisi API)
test('C09/N06 pengumuman aktif muncul di endpoint publik; rentang terbalik ditolak tanpa baris', async ({ api }) => {
  const ops = await makeAdmin(api, 'OPS_ADMIN');
  const title = `Promo ${Date.now()}`;
  const now = Date.now();
  const iso = (ms: number) => new Date(now + ms).toISOString();
  const bad = await api.post(`${API}/admin/announcements`, {
    headers: ops.session,
    data: { title, body: 'x', severity: 'INFO', audience: 'BUYER', starts_at: iso(3600_000), ends_at: iso(0), is_active: true },
  });
  await expectError(bad, 400, 'VALIDATION_ERROR', 'Input tidak valid.');
  expect(Number(sql(`SELECT count(*) FROM announcements WHERE title='${title}'`))).toBe(0);
  const ok = await api.post(`${API}/admin/announcements`, {
    headers: ops.session,
    data: { title, body: 'Isi', severity: 'INFO', audience: 'BUYER', starts_at: iso(-60_000), ends_at: iso(3600_000), is_active: true },
  });
  expect(ok.status(), await ok.text()).toBe(201);
  const pub = await api.get(`${API}/public/announcements?audience=BUYER`, { headers: clientHeaders() });
  expect(pub.status()).toBe(200);
  expect(JSON.stringify(await pub.json())).toContain(title);
  const seller = await api.get(`${API}/public/announcements?audience=SELLER`, { headers: clientHeaders({ app: 'web-seller' }) });
  expect(JSON.stringify(await seller.json())).not.toContain(title);
});
