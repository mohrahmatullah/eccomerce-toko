import { expect } from '@playwright/test';
import fs from 'node:fs';
import { ADMIN_PASSWORD, API, makeAdmin } from '../../support/api';
import { adminPage, expireReauth, seedBuyer, seedOrder, sql, test, type Role } from '../../fixtures/admin';

const NAV_BY_ROLE: Record<Role, string[]> = {
  SUPER_ADMIN: ['dashboard', 'orders', 'stores', 'buyers', 'disputes', 'fraud-flags', 'reviews', 'notifications', 'wa-templates', 'categories', 'announcements', 'reports', 'settings', 'admins', 'audit'],
  OPS_ADMIN: ['dashboard', 'orders', 'stores', 'buyers', 'disputes', 'fraud-flags', 'reviews', 'notifications', 'wa-templates', 'categories', 'announcements', 'reports'],
  DISPUTE_MEDIATOR: ['dashboard', 'orders', 'stores', 'buyers', 'disputes', 'fraud-flags', 'notifications'],
  SUPPORT_VIEWER: ['dashboard', 'orders', 'stores', 'buyers', 'disputes', 'fraud-flags', 'notifications'],
};
const ALL_PATHS: Record<string, string> = {
  dashboard: '/admin/dashboard', orders: '/admin/orders', stores: '/admin/stores', buyers: '/admin/buyers', disputes: '/admin/disputes', 'fraud-flags': '/admin/fraud-flags',
  reviews: '/admin/reviews', notifications: '/admin/notifications', 'wa-templates': '/admin/wa-templates', categories: '/admin/categories',
  announcements: '/admin/announcements', reports: '/admin/reports', settings: '/admin/settings', admins: '/admin/admins', audit: '/admin/audit',
};
const KEY = 'retention_kyc_months';
const settingValue = () => sql(`SELECT value FROM system_settings WHERE key='${KEY}'`);

// admin-console-C01
test('C01 dasbor menampilkan kartu KPI sesuai data seed', async ({ browser, baseURL, api }) => {
  const sa = await makeAdmin(api, 'SUPER_ADMIN');
  const b = await seedBuyer(api, `Pembeli KPI ${Date.now()}`);
  seedOrder(b.user.id);
  const { ctx, page } = await adminPage(browser, baseURL!, sa, 'SUPER_ADMIN');
  await page.goto('/admin/dashboard');
  await expect(page.getByText('Pesanan hari ini')).toBeVisible();
  await expect(page.getByText('Sengketa terbuka')).toBeVisible();
  await expect(page.getByTestId('kpi-orders-active-value')).not.toHaveText('');
  expect(Number((await page.getByTestId('kpi-orders-active-value').innerText()).replace(/\D/g, ''))).toBeGreaterThanOrEqual(1);
  await ctx.close();
});

// admin-console-C02
test('C02 SUPER_ADMIN melihat semua menu dan membukanya', async ({ browser, baseURL, api }) => {
  const sa = await makeAdmin(api, 'SUPER_ADMIN');
  const { ctx, page } = await adminPage(browser, baseURL!, sa, 'SUPER_ADMIN');
  await page.goto('/admin/dashboard');
  for (const id of NAV_BY_ROLE.SUPER_ADMIN) await expect(page.getByTestId(`nav-${id}`)).toBeVisible();
  for (const id of ['buyers', 'settings', 'admins', 'audit', 'announcements', 'reports']) {
    await page.getByTestId(`nav-${id}`).click();
    await expect(page).toHaveURL(new RegExp(`${ALL_PATHS[id]}$`));
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
  }
  await ctx.close();
});

// admin-console-C10: tiap menu yang sebelumnya tidak dibuka tes dibuka satu per satu lewat klik menu
test('C10 SUPER_ADMIN membuka menu satu per satu: pesanan, toko, sengketa, log WA, flag fraud, ulasan, template WA, kategori', async ({ browser, baseURL, api }) => {
  const sa = await makeAdmin(api, 'SUPER_ADMIN');
  const { ctx, page } = await adminPage(browser, baseURL!, sa, 'SUPER_ADMIN');
  await page.goto('/admin/dashboard');
  const menus: Array<[string, string]> = [
    ['orders', 'Pesanan'], ['stores', 'Toko'], ['disputes', 'Sengketa'], ['notifications', 'Notifikasi'],
    ['fraud-flags', 'Flag fraud'], ['reviews', 'Ulasan'], ['wa-templates', 'Templat WhatsApp'], ['categories', 'Kategori'],
  ];
  for (const [id, heading] of menus) {
    await page.getByTestId(`nav-${id}`).click();
    await expect(page).toHaveURL(new RegExp(`${ALL_PATHS[id]}$`));
    await expect(page.getByRole('heading', { level: 1 })).toContainText(heading);
    await page.waitForLoadState('networkidle');
    await expect(page.getByRole('alert')).toHaveCount(0); // galat muat data (mis. API 500) juga gagal di sini
  }
  await ctx.close();
});

// admin-console-C11 (halaman flag fraud, A79): flag OPEN dari seed tampil; SUPPORT_VIEWER boleh membaca
test('C11 halaman flag fraud menampilkan flag OPEN dengan jenis, subjek, detail, dan status', async ({ browser, baseURL, api }) => {
  const sv = await makeAdmin(api, 'SUPPORT_VIEWER');
  const subject = `e2e-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
  sql(`INSERT INTO fraud_flags (id, kind, subject_type, subject_id, detail) VALUES (gen_random_uuid(), 'MOCK_GPS_REPEAT', 'USER', '${subject}', '{"incidents_24h": 4}')`);
  const { ctx, page } = await adminPage(browser, baseURL!, sv, 'SUPPORT_VIEWER');
  await page.goto('/admin/fraud-flags');
  const row = page.getByTestId('flag-row').filter({ hasText: 'incidents_24h: 4' }).filter({ has: page.getByTitle(subject) });
  await expect(row).toHaveCount(1);
  await expect(row).toContainText('GPS palsu berulang');
  await expect(row.getByTestId('status-badge')).toContainText('Terbuka');
  await ctx.close();
});

// admin-console-C03 dan N01
test('C03/N01 OPS menangguhkan pembeli: tanpa alasan ditolak, dengan alasan berhasil dan teraudit', async ({ browser, baseURL, api }) => {
  const ops = await makeAdmin(api, 'OPS_ADMIN');
  const b = await seedBuyer(api, `Budi ${Date.now()}`);
  const { ctx, page } = await adminPage(browser, baseURL!, ops, 'OPS_ADMIN');
  await page.goto(`/admin/buyers/${b.user.id}`);
  await page.getByTestId('buyer-suspend').click();
  await page.getByTestId('reason-confirm').click();
  await expect(page.getByTestId('reason-error')).toHaveText('Input tidak valid.');
  expect(sql(`SELECT status FROM users WHERE id='${b.user.id}'`)).toBe('ACTIVE');
  await page.getByLabel('Alasan (wajib)').fill('Penipuan COD');
  await page.getByTestId('reason-confirm').click();
  await expect(page.getByTestId('buyer-status')).toContainText('Ditangguhkan');
  expect(sql(`SELECT status FROM users WHERE id='${b.user.id}'`)).toBe('SUSPENDED');
  expect(Number(sql(`SELECT count(*) FROM admin_audit_logs WHERE admin_id='${ops.id}' AND action='USER_SUSPEND' AND target_id='${b.user.id}'`))).toBe(1);
  await ctx.close();
});

// admin-console-C04, N02, N04 (re-auth memakai password; frd-review A77)
test('C04/N02/N04 ubah setting: di luar rentang ditolak, password salah ditolak, benar berhasil, riwayat bertambah', async ({ browser, baseURL, api }) => {
  const sa = await makeAdmin(api, 'SUPER_ADMIN');
  const original = settingValue();
  const { ctx, page } = await adminPage(browser, baseURL!, sa, 'SUPER_ADMIN');
  try {
    await page.goto('/admin/settings');
    await page.getByTestId('setting-filter').fill(KEY);
    const r = page.locator(`[data-key="${KEY}"]`);
    await r.getByTestId('setting-edit').click();
    await r.getByTestId('setting-input').fill('99999');
    await r.getByTestId('setting-save').click();
    await expect(r.getByText('Input tidak valid.')).toBeVisible();
    expect(settingValue()).toBe(original);

    expireReauth(sa);
    await r.getByTestId('setting-input').fill('77');
    await r.getByTestId('setting-save').click();
    await page.getByTestId('reauth-password').fill('password-salah-1');
    await page.getByTestId('reauth-submit').click();
    await expect(page.getByTestId('reauth-error')).toBeVisible();
    expect(settingValue()).toBe(original);
    await page.getByTestId('reauth-password').fill(ADMIN_PASSWORD);
    await page.getByTestId('reauth-submit').click();
    await expect(r.getByTestId('setting-value')).toHaveText('77');
    expect(settingValue()).toBe('77');
    expect(Number(sql(`SELECT count(*) FROM system_settings_history WHERE key='${KEY}' AND new_value::text='77'`))).toBeGreaterThanOrEqual(1);

    // admin-console-C05: rollback
    await r.getByTestId('setting-history').click();
    await page.getByTestId('setting-rollback').click();
    await expect(r.getByTestId('setting-value')).toHaveText(original);
    expect(settingValue()).toBe(original);
  } finally {
    sql(`UPDATE system_settings SET value='${original}'::jsonb WHERE key='${KEY}'`);
    await ctx.close();
  }
});

// admin-console-C06 dan N05
test('C06/N05 SUPER membuat OPS, email duplikat ditolak, lalu menonaktifkan', async ({ browser, baseURL, api }) => {
  const sa = await makeAdmin(api, 'SUPER_ADMIN');
  const email = `ops-${Date.now()}@example.test`;
  const { ctx, page } = await adminPage(browser, baseURL!, sa, 'SUPER_ADMIN');
  await page.goto('/admin/admins');
  const create = async () => {
    await page.getByTestId('admin-create').click();
    await page.getByLabel('Email').fill(email);
    await page.getByLabel('Nama lengkap').fill('Ops Baru');
    await page.getByLabel('Sandi awal (min. 8 karakter)').fill('Sandi-Panjang-1');
    await page.getByTestId('admin-create-submit').click();
  };
  await create();
  const row = page.locator(`[data-email="${email}"]`);
  await expect(row).toBeVisible();
  expect(sql(`SELECT admin_role FROM users WHERE email='${email}'`)).toBe('OPS_ADMIN');
  await create();
  await expect(page.getByTestId('admin-create-error')).toHaveText('Data sudah ada.');
  await page.getByRole('button', { name: 'Batal' }).click();
  await row.getByTestId('admin-deactivate').click();
  await page.getByTestId('admin-deactivate-confirm').click();
  await expect(row.getByTestId('admin-status')).toContainText('Nonaktif');
  expect(sql(`SELECT status FROM users WHERE email='${email}'`)).toBe('SUSPENDED');
  await ctx.close();
});

// admin-console-C07
test('C07 audit log: filter aksi dan ekspor CSV terunduh', async ({ browser, baseURL, api }) => {
  const sa = await makeAdmin(api, 'SUPER_ADMIN');
  const b = await seedBuyer(api, `Audit ${Date.now()}`);
  const { ctx, page } = await adminPage(browser, baseURL!, sa, 'SUPER_ADMIN');
  await page.goto(`/admin/buyers/${b.user.id}`);
  await page.getByTestId('buyer-suspend').click();
  await page.getByLabel('Alasan (wajib)').fill('Uji audit');
  await page.getByTestId('reason-confirm').click();
  await expect(page.getByTestId('buyer-status')).toContainText('Ditangguhkan');
  await page.goto('/admin/audit');
  await page.getByLabel('Filter aksi (mis. USER_SUSPEND)').fill('USER_SUSPEND');
  await page.getByTestId('audit-filter').click();
  await expect(page.getByTestId('audit-row').first()).toContainText('USER_SUSPEND');
  await expect(page.getByRole('button', { name: /hapus|ubah/i })).toHaveCount(0);
  const [dl] = await Promise.all([page.waitForEvent('download'), page.getByTestId('audit-export').click()]);
  const text = fs.readFileSync((await dl.path())!, 'utf8');
  expect(text.split('\r\n')[0]).toBe('id,waktu,admin,aksi,target_tipe,target_id,alasan,ip');
  expect(text).toContain('USER_SUSPEND');
  await ctx.close();
});

// admin-console-C08
test('C08 OPS mengunduh orders.csv', async ({ browser, baseURL, api }) => {
  const ops = await makeAdmin(api, 'OPS_ADMIN');
  const b = await seedBuyer(api, `Laporan ${Date.now()}`);
  seedOrder(b.user.id);
  const { ctx, page } = await adminPage(browser, baseURL!, ops, 'OPS_ADMIN');
  await page.goto('/admin/reports');
  const [dl] = await Promise.all([page.waitForEvent('download'), page.getByTestId('report-orders').click()]);
  expect(dl.suggestedFilename()).toBe('orders.csv');
  expect(fs.readFileSync((await dl.path())!, 'utf8').split('\r\n')[0]).toBe('kode_pesanan,dibuat,status,toko,pembeli,subtotal,ongkir,total');
  await ctx.close();
});

// admin-console-C09 dan N06
test('C09/N06 OPS membuat pengumuman; rentang terbalik ditolak tanpa baris', async ({ browser, baseURL, api }) => {
  const ops = await makeAdmin(api, 'OPS_ADMIN');
  const title = `Info ${Date.now()}`;
  const { ctx, page } = await adminPage(browser, baseURL!, ops, 'OPS_ADMIN');
  await page.goto('/admin/announcements');
  await page.getByTestId('ann-create').click();
  await page.getByLabel('Judul (3-80 karakter)').fill(title);
  await page.getByTestId('ann-start').fill('2030-01-02T10:00');
  await page.getByTestId('ann-end').fill('2030-01-01T10:00');
  await page.getByTestId('ann-submit').click();
  await expect(page.getByTestId('ann-error')).toHaveText('Input tidak valid.');
  expect(Number(sql(`SELECT count(*) FROM announcements WHERE title='${title}'`))).toBe(0);
  const now = new Date();
  const local = (d: Date) => new Date(d.getTime() - d.getTimezoneOffset() * 60000).toISOString().slice(0, 16);
  await page.getByTestId('ann-start').fill(local(new Date(now.getTime() - 3600_000)));
  await page.getByTestId('ann-end').fill(local(new Date(now.getTime() + 86400_000)));
  await page.getByTestId('ann-submit').click();
  await expect(page.getByTestId('ann-title').filter({ hasText: title })).toBeVisible();
  const pub = await api.get(`${API}/public/announcements?audience=BUYER`, { headers: { 'X-App-Id': 'com.daridanke.buyer', 'X-App-Version': '1.0.0', 'X-Device-Id': crypto.randomUUID() } });
  expect(JSON.stringify(await pub.json())).toContain(title);
  await ctx.close();
});

// admin-console-E01
test('E01 pencarian pembeli tanpa hasil menampilkan state kosong', async ({ browser, baseURL, api }) => {
  const sv = await makeAdmin(api, 'SUPPORT_VIEWER');
  const { ctx, page } = await adminPage(browser, baseURL!, sv, 'SUPPORT_VIEWER');
  await page.goto('/admin/buyers');
  await page.getByLabel('Cari nama atau nomor').fill(`tidak-ada-${Date.now()}`);
  await page.getByTestId('buyer-search-submit').click();
  await expect(page.getByTestId('buyers-empty')).toBeVisible();
  await ctx.close();
});

// admin-console-M01, M02, M03: menu terlihat sesuai peran; URL langsung ke menu lain ditolak di layar
for (const [id, role] of [['M01', 'SUPPORT_VIEWER'], ['M02', 'OPS_ADMIN'], ['M03', 'DISPUTE_MEDIATOR']] as const) {
  test(`${id} ${role}: hanya menu yang diizinkan terlihat; URL langsung ke menu lain -> penolakan`, async ({ browser, baseURL, api }) => {
    const admin = await makeAdmin(api, role);
    const { ctx, page } = await adminPage(browser, baseURL!, admin, role);
    await page.goto('/admin/dashboard');
    const allowed = NAV_BY_ROLE[role];
    for (const nav of Object.keys(ALL_PATHS)) {
      await expect(page.getByTestId(`nav-${nav}`)).toHaveCount(allowed.includes(nav) ? 1 : 0);
    }
    for (const nav of Object.keys(ALL_PATHS).filter((n) => !allowed.includes(n))) {
      await page.goto(ALL_PATHS[nav]);
      await expect(page.getByRole('alert')).toContainText('Anda tidak memiliki izin untuk tindakan ini.');
    }
    await ctx.close();
  });
}
