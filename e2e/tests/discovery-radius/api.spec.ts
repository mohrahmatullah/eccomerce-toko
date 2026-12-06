import { test, expect, type APIRequestContext } from '@playwright/test';
import { API, expectError, registerBuyer, registerSeller, sql } from '../../support/api';
import { auth } from '../../support/stores';
import { category, centre, here, productIn, storeAt, type Centre } from '../../support/discovery';
import { randomUUID } from 'node:crypto';

const get = async (request: APIRequestContext, b: Awaited<ReturnType<typeof registerBuyer>>, path: string) =>
  request.get(`${API}${path}`, { headers: auth(b) });
const names = (j: { data: Array<{ name: string }> }) => j.data.map((x) => x.name);

async function ctx(request: APIRequestContext) {
  return { b: await registerBuyer(request), c: centre() };
}

// discovery-radius-C03
test('C03 pencarian typo "tomt" menemukan Tomat', async ({ request }) => {
  const { b, c } = await ctx(request);
  const s = storeAt(c, 500);
  productIn(s, category(), 'Tomat Segar', 18000);
  const res = await get(request, b, `/buyer/discover/products?${here(c, '&q=tomt')}`);
  expect(res.status(), await res.text()).toBe(200);
  expect(names(await res.json())).toContain('Tomat Segar');
});

// discovery-radius-C04
test('C04 kategori, harga, open_only, dan urutan', async ({ request }) => {
  const { b, c } = await ctx(request);
  const open = storeAt(c, 400);
  const closed = storeAt(c, 300, { open: false });
  const sayur = category('Sayur');
  const buah = category('Buah');
  productIn(open, sayur, 'Bayam', 5000);
  productIn(open, sayur, 'Tomat', 18000);
  productIn(open, buah, 'Apel', 30000);
  productIn(closed, sayur, 'Wortel Tutup', 7000);
  const res = await get(request, b, `/buyer/discover/products?${here(c, `&category_id=${sayur}&min_price=6000&open_only=true&sort=price_desc`)}`);
  expect(names(await res.json())).toEqual(['Tomat']);
  const asc = await get(request, b, `/buyer/discover/products?${here(c, `&category_id=${sayur}&sort=price_asc`)}`);
  expect(names(await asc.json())).toEqual(['Bayam', 'Wortel Tutup', 'Tomat']);
});

// discovery-radius-C05
test('C05 detail toko, produk, dan ulasan; "Tersisa 3"', async ({ request }) => {
  const { b, c } = await ctx(request);
  const s = storeAt(c, 600, { name: 'Toko Detail', rating: 4.5 });
  const p = productIn(s, category(), 'Tomat', 18000, { stock: 3 });
  const st = await (await get(request, b, `/buyer/stores/${s}?${here(c)}`)).json();
  expect(st.data.name).toBe('Toko Detail');
  const pd = await (await get(request, b, `/buyer/products/${p}?${here(c)}`)).json();
  expect([pd.data.is_available, pd.data.stock_hint]).toEqual([true, 'Tersisa 3']);
  const list = await (await get(request, b, `/buyer/stores/${s}/products?${here(c)}`)).json();
  expect(names(list)).toEqual(['Tomat']);
  // ulasan: baca saja; yang disembunyikan tidak tampil
  const buyer2 = await registerBuyer(request);
  for (const [hidden, comment] of [[false, 'Bagus'], [true, 'Rahasia']] as const) {
    const o = randomUUID();
    sql(
      `INSERT INTO orders (id, order_code, short_code, buyer_id, store_id, status, subtotal_amount, delivery_fee, total_amount, recipient_name, recipient_phone, address_text, delivery_point, buyer_gps_point, store_point_snapshot, store_radius_snapshot_m, distance_m, idempotency_key) ` +
        `SELECT '${o}', 'DDK-R-${o.slice(0, 8)}', 'r${o.slice(0, 6)}', '${buyer2.user.id}', '${s}', 'COMPLETED', 1000, 0, 1000, 'B', '+6281200000001', 'Jl', location, location, location, 3000, 100, gen_random_uuid() FROM stores WHERE id='${s}'`,
    );
    sql(`INSERT INTO reviews (id, order_id, buyer_id, store_id, rating, comment, is_hidden) VALUES (gen_random_uuid(), '${o}', '${buyer2.user.id}', '${s}', 5, '${comment}', ${hidden})`);
  }
  const rv = await (await get(request, b, `/buyer/stores/${s}/reviews`)).json();
  expect(rv.data.map((r: { comment: string }) => r.comment)).toEqual(['Bagus']);
});

// discovery-radius-C06
test('C06 ongkir TIERED pada 1500 m = 5000', async ({ request }) => {
  const { b, c } = await ctx(request);
  storeAt(c, 1500, { feeMode: 'TIERED', tiers: [{ up_to_m: 1000, fee: 0 }, { up_to_m: 3000, fee: 5000 }] });
  const j = await (await get(request, b, `/buyer/discover/stores?${here(c, '&radius_m=3000')}`)).json();
  expect(j.data[0].estimated_fee).toBe(5000);
});

// discovery-radius-C08
test('C08 toko 800 m, radius 3000, filter 5000: muncul dengan distance 800', async ({ request }) => {
  const { b, c } = await ctx(request);
  storeAt(c, 800, { radius: 3000 });
  const j = await (await get(request, b, `/buyer/discover/stores?${here(c, '&radius_m=5000')}`)).json();
  expect(j.data.map((s: { distance_m: number }) => s.distance_m)).toEqual([800]);
});

// discovery-radius-C09
test('C09 25 toko: halaman 1 lalu kursor tanpa duplikat', async ({ request }) => {
  const { b, c } = await ctx(request);
  for (let i = 0; i < 25; i++) storeAt(c, 100 + i * 60);
  const p1 = await (await get(request, b, `/buyer/discover/stores?${here(c)}`)).json();
  expect(p1.data).toHaveLength(20);
  const p2 = await (await get(request, b, `/buyer/discover/stores?${here(c, `&cursor=${p1.meta.next_cursor}`)}`)).json();
  expect(p2.data).toHaveLength(5);
  const ids = [...p1.data, ...p2.data].map((s: { id: string }) => s.id);
  expect(new Set(ids).size).toBe(25);
});

// discovery-radius-C10
test('C10 jarak 1234 m dibulatkan ke atas 10 m menjadi 1240', async ({ request }) => {
  const { b, c } = await ctx(request);
  storeAt(c, 1234);
  const j = await (await get(request, b, `/buyer/discover/stores?${here(c, '&radius_m=3000')}`)).json();
  expect(j.data[0].distance_m).toBe(1240);
});

// discovery-radius-N01 dan M02
test('N01/M02 toko jauh: detail 404 NOT_FOUND', async ({ request }) => {
  const { b, c } = await ctx(request);
  const far = storeAt(c, 2000, { radius: 1000 });
  await expectError(await get(request, b, `/buyer/stores/${far}?${here(c)}`), 404, 'NOT_FOUND');
});

// discovery-radius-N02..N06 dan M03
test('N02-N06/M03 validasi parameter', async ({ request }) => {
  const { b, c } = await ctx(request);
  await expectError(await get(request, b, `/buyer/discover/stores?${here(c, '&radius_m=7000')}`), 400, 'VALIDATION_ERROR', 'Radius tidak tersedia.');
  await expectError(await get(request, b, `/buyer/discover/stores?${here(c, '&q=a')}`), 400, 'VALIDATION_ERROR', 'Kata kunci minimal 2 karakter.');
  await expectError(await get(request, b, `/buyer/discover/products?${here(c, '&min_price=9000&max_price=100')}`), 400, 'VALIDATION_ERROR', 'Harga minimum tidak boleh lebih besar dari maksimum.');
  await expectError(await get(request, b, `/buyer/discover/stores?${here(c, '&limit=51')}`), 400, 'VALIDATION_ERROR', 'Limit maksimal 50.');
  await expectError(await get(request, b, `/buyer/discover/stores?lat=35.68&lng=139.69`), 400, 'VALIDATION_ERROR', 'Lokasi di luar wilayah Indonesia.');
  await expectError(await get(request, b, `/buyer/discover/stores?${here(c, '&cursor=rusak')}`), 400, 'VALIDATION_ERROR', 'Cursor tidak valid.');
});

// discovery-radius-N07
test('N07 is_mock=true: 403 MOCK_LOCATION_DETECTED dan event tercatat', async ({ request }) => {
  const { b, c } = await ctx(request);
  await expectError(await get(request, b, `/buyer/discover/stores?${here(c, '&is_mock=true')}`), 403, 'MOCK_LOCATION_DETECTED', 'Matikan aplikasi lokasi palsu.');
  expect(sql(`SELECT count(*) FROM gps_integrity_events WHERE user_id='${b.user.id}'`)).toBe('1');
});

// discovery-radius-N08
test('N08 lonjakan 80 permintaan sekaligus: sebagian 429 dengan Retry-After', async ({ request }) => {
  // GCRA memulihkan 1 slot per detik; permintaan berurutan yang lambat tidak pernah penuh, jadi kirim serentak.
  const { b, c } = await ctx(request);
  const rs = await Promise.all(Array.from({ length: 80 }, () => get(request, b, `/buyer/discover/stores?${here(c)}`)));
  const limited = rs.filter((r) => r.status() === 429);
  expect(limited.length).toBeGreaterThan(0);
  expect(rs.filter((r) => r.status() === 200).length).toBeGreaterThanOrEqual(55);
  expect(Number(limited[0].headers()['retry-after'])).toBeGreaterThan(0);
  expect((await limited[0].json()).error.code).toBe('RATE_LIMITED');
});

// discovery-radius-E02
test('E02 pembeli 2000 m, radius toko 1000: tidak muncul', async ({ request }) => {
  const { b, c } = await ctx(request);
  storeAt(c, 2000, { radius: 1000 });
  const j = await (await get(request, b, `/buyer/discover/stores?${here(c, '&radius_m=5000')}`)).json();
  expect(j.data).toHaveLength(0);
});

// discovery-radius-E03
test('E03 toko tutup: tersembunyi dengan open_only, "Tutup" tanpa open_only', async ({ request }) => {
  const { b, c } = await ctx(request);
  storeAt(c, 300, { open: false, name: 'Toko Tutup' });
  const all = await (await get(request, b, `/buyer/discover/stores?${here(c)}`)).json();
  expect(all.data.map((s: { is_open: boolean }) => s.is_open)).toEqual([false]);
  const only = await (await get(request, b, `/buyer/discover/stores?${here(c, '&open_only=true')}`)).json();
  expect(only.data).toHaveLength(0);
});

// discovery-radius-E04
test('E04 stok 0: hanya produk tanpa pelacakan stok yang tampil', async ({ request }) => {
  const { b, c } = await ctx(request);
  const s = storeAt(c, 300);
  const k = category();
  productIn(s, k, 'Air Bebas', 3000, { track: false, stock: 0 });
  productIn(s, k, 'Cabai Habis', 40000, { track: true, stock: 0 });
  const j = await (await get(request, b, `/buyer/discover/products?${here(c)}`)).json();
  expect(names(j)).toEqual(['Air Bebas']);
});

// discovery-radius-E05
test('E05 toko disuspend dalam TTL cache: langsung hilang', async ({ request }) => {
  const { b, c } = await ctx(request);
  const keep = storeAt(c, 200, { name: 'Tetap' });
  const gone = storeAt(c, 300, { name: 'Disuspend' });
  const path = `/buyer/discover/stores?${here(c, '&radius_m=3000')}`;
  expect(names(await (await get(request, b, path)).json()).sort()).toEqual(['Disuspend', 'Tetap']);
  sql(`UPDATE stores SET status='SUSPENDED' WHERE id='${gone}'`);
  expect(names(await (await get(request, b, path)).json())).toEqual(['Tetap']);
  expect(keep).toBeTruthy();
});

// discovery-radius-E06
test('E06 produk dinonaktifkan: detail is_available=false', async ({ request }) => {
  const { b, c } = await ctx(request);
  const s = storeAt(c, 300);
  const p = productIn(s, category(), 'Wortel', 9000);
  sql(`UPDATE products SET status='INACTIVE' WHERE id='${p}'`);
  const j = await (await get(request, b, `/buyer/products/${p}?${here(c)}`)).json();
  expect(j.data.is_available).toBe(false);
});

// discovery-radius-M01
test('M01 token penjual: 403 FORBIDDEN_ROLE', async ({ request }) => {
  const seller = await registerSeller(request);
  const c: Centre = centre();
  const res = await request.get(`${API}/buyer/discover/stores?${here(c)}`, { headers: auth(seller) });
  await expectError(res, 403, 'FORBIDDEN_ROLE');
});

// discovery-radius-M04
test('M04 tanpa token: 401 UNAUTHENTICATED', async ({ request }) => {
  const res = await request.get(`${API}/buyer/discover/stores?${here(centre())}`, { headers: { 'X-App-Id': 'com.daridanke.buyer', 'X-App-Version': '1.0.0' } });
  await expectError(res, 401, 'UNAUTHENTICATED');
});

// discovery-radius-M05
test('M05 q berisi SQL: 200 kosong, tabel stores utuh', async ({ request }) => {
  const { b, c } = await ctx(request);
  storeAt(c, 300);
  const before = sql('SELECT count(*) FROM stores');
  const res = await get(request, b, `/buyer/discover/products?${here(c, `&q=${encodeURIComponent("x'; DROP TABLE stores;--")}`)}`);
  expect(res.status()).toBe(200);
  expect((await res.json()).data).toHaveLength(0);
  expect(Number(sql('SELECT count(*) FROM stores'))).toBeGreaterThanOrEqual(Number(before));
});
