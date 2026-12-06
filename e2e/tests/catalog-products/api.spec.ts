import { test, expect } from '@playwright/test';
import { API, expectError, makeAdmin, registerBuyer, seedOrder, setSetting, sql } from '../../support/api';
import { auth, createActiveStore, createStore } from '../../support/stores';
import { createCategory, createProduct, productBody, productPhoto, unverifiedPhoto } from '../../support/products';
import { randomUUID } from 'node:crypto';

// Setiap tes membuat admin, toko, dan kategori sendiri (tanpa data bersama).
async function setup(request: Parameters<typeof makeAdmin>[0]) {
  const admin = await makeAdmin(request, 'OPS_ADMIN');
  const store = await createActiveStore(request, admin);
  const category_id = await createCategory(request, admin);
  return { admin, store, category_id };
}

// catalog-products-C06
test('C06 kategori dinonaktifkan tidak ada di GET publik', async ({ request }) => {
  const admin = await makeAdmin(request, 'OPS_ADMIN');
  const id = await createCategory(request, admin);
  const before = await (await request.get(`${API}/public/categories`)).text();
  expect(before).toContain(id);
  const off = await request.put(`${API}/admin/categories/${id}`, { headers: admin.session, data: { name: 'Mati', is_active: false } });
  expect(off.status(), await off.text()).toBe(200);
  expect(await (await request.get(`${API}/public/categories`)).text()).not.toContain(id);
});

// catalog-products-C07
test('C07 kata terlarang: produk menunggu moderasi', async ({ request }) => {
  const { store, category_id } = await setup(request);
  setSetting('prohibited_keywords', ['dilarangkeras']);
  const res = await request.post(`${API}/seller/products`, {
    headers: auth(store.seller),
    data: await productBody(request, store, { category_id, name: 'Barang Dilarangkeras Baru' }),
  });
  expect(res.status(), await res.text()).toBe(201);
  const j = await res.json();
  expect(j.data.message).toBe('Produk menunggu moderasi.');
  expect(sql(`SELECT moderation_flag FROM products WHERE id='${j.data.product.id}'`)).toBe('t');
  setSetting('prohibited_keywords', []);
});

// catalog-products-C08
test('C08 hapus produk yang pernah dipesan: tak tampil, snapshot utuh', async ({ request }) => {
  const { store, category_id } = await setup(request);
  const id = await createProduct(request, store, { category_id, name: 'Beras Pandan', price: 15000 });
  const buyer = await registerBuyer(request);
  const o = seedOrder(buyer.user.id);
  sql(
    `INSERT INTO order_items (id, order_id, product_id, product_name, unit, unit_price, qty, line_total) VALUES (gen_random_uuid(), '${o.orderId}', '${id}', 'Beras Pandan', 'kg', 15000, 2, 30000)`,
  );
  const del = await request.delete(`${API}/seller/products/${id}`, { headers: auth(store.seller) });
  expect(del.status(), await del.text()).toBeLessThan(300);
  const list = await (await request.get(`${API}/seller/products`, { headers: auth(store.seller) })).text();
  expect(list).not.toContain(id);
  expect(sql(`SELECT deleted_at IS NOT NULL FROM products WHERE id='${id}'`)).toBe('t');
  expect(sql(`SELECT product_name || ':' || unit_price FROM order_items WHERE order_id='${o.orderId}'`)).toBe('Beras Pandan:15000');
});

// catalog-products-N01
test('N01 harga 50 dan 60.000.000 ditolak', async ({ request }) => {
  const { store, category_id } = await setup(request);
  for (const price of [50, 60_000_000]) {
    const res = await request.post(`${API}/seller/products`, {
      headers: auth(store.seller),
      data: await productBody(request, store, { category_id, price }),
    });
    expect(res.status(), await res.text()).toBe(400);
  }
  expect(sql(`SELECT count(*) FROM products WHERE store_id='${store.storeId}'`)).toBe('0');
});

// catalog-products-N02
test('N02 stok -1 ditolak, stok lama tetap', async ({ request }) => {
  const { store, category_id } = await setup(request);
  const id = await createProduct(request, store, { category_id, stock: 7 });
  const res = await request.patch(`${API}/seller/products/${id}/stock`, { headers: auth(store.seller), data: { stock: -1 } });
  expect(res.status(), await res.text()).toBe(400);
  expect(sql(`SELECT stock::float8 FROM products WHERE id='${id}'`)).toBe('7');
});

// catalog-products-N03
test('N03 foto tidak lolos verifikasi ditolak', async ({ request }) => {
  const { store, category_id } = await setup(request);
  const res = await request.post(`${API}/seller/products`, {
    headers: auth(store.seller),
    data: await productBody(request, store, { category_id, media_ids: [unverifiedPhoto(store)] }),
  });
  await expectError(res, 400, 'VALIDATION_ERROR', 'Foto harus jpg, png, atau webp maksimal 5 MB.');
  expect(sql(`SELECT count(*) FROM products WHERE store_id='${store.storeId}'`)).toBe('0');
});

// catalog-products-N04
test('N04 toko PENDING: publikasi 409 STORE_NOT_ACTIVE, produk INACTIVE', async ({ request }) => {
  const admin = await makeAdmin(request, 'OPS_ADMIN');
  const store = await createStore(request); // PENDING_REVIEW
  const category_id = await createCategory(request, admin);
  const res = await request.post(`${API}/seller/products`, {
    headers: auth(store.seller),
    data: await productBody(request, store, { category_id, status: 'ACTIVE' }),
  });
  await expectError(res, 409, 'STORE_NOT_ACTIVE');
  const draft = await request.post(`${API}/seller/products`, {
    headers: auth(store.seller),
    data: await productBody(request, store, { category_id, status: 'INACTIVE' }),
  });
  expect(draft.status(), await draft.text()).toBe(201);
  expect(sql(`SELECT string_agg(DISTINCT status::text, ',') FROM products WHERE store_id='${store.storeId}'`)).toBe('INACTIVE');
});

// catalog-products-N05
test('N05 kategori terlarang: 422 PROHIBITED_CATEGORY', async ({ request }) => {
  const admin = await makeAdmin(request, 'OPS_ADMIN');
  const store = await createActiveStore(request, admin);
  const category_id = await createCategory(request, admin, { is_prohibited: true });
  const res = await request.post(`${API}/seller/products`, {
    headers: auth(store.seller),
    data: await productBody(request, store, { category_id }),
  });
  await expectError(res, 422, 'PROHIBITED_CATEGORY');
  expect(sql(`SELECT count(*) FROM products WHERE store_id='${store.storeId}'`)).toBe('0');
});

// catalog-products-N06
test('N06 hapus kategori berisi produk: 409 CATEGORY_NOT_EMPTY', async ({ request }) => {
  const { admin, store, category_id } = await setup(request);
  await createProduct(request, store, { category_id });
  const res = await request.delete(`${API}/admin/categories/${category_id}`, { headers: admin.session });
  await expectError(res, 409, 'CATEGORY_NOT_EMPTY');
  expect(sql(`SELECT count(*) FROM categories WHERE id='${category_id}'`)).toBe('1');
});

// catalog-products-N07
test('N07 subkategori level 3 ditolak', async ({ request }) => {
  const admin = await makeAdmin(request, 'OPS_ADMIN');
  const l1 = await createCategory(request, admin);
  const l2 = await createCategory(request, admin, { parent_id: l1 });
  const res = await request.post(`${API}/admin/categories`, { headers: admin.session, data: { name: 'Level Tiga', parent_id: l2 } });
  expect(res.status(), await res.text()).toBe(400);
  expect(sql(`SELECT count(*) FROM categories WHERE name='Level Tiga'`)).toBe('0');
});

// catalog-products-E01
test('E01 kg langkah 0.5 stok 12.5 tersimpan NUMERIC', async ({ request }) => {
  const { store, category_id } = await setup(request);
  const id = await createProduct(request, store, { category_id, unit: 'kg', qty_step: 0.5, stock: 12.5 });
  expect(sql(`SELECT stock::text FROM products WHERE id='${id}'`)).toBe('12.500');
});

// catalog-products-E02
test('E02 ubah harga saat order pending: snapshot order lama tetap', async ({ request }) => {
  const { store, category_id } = await setup(request);
  const id = await createProduct(request, store, { category_id, name: 'Gula Pasir', price: 14000 });
  const buyer = await registerBuyer(request);
  const o = seedOrder(buyer.user.id, 'PENDING_SELLER');
  sql(
    `INSERT INTO order_items (id, order_id, product_id, product_name, unit, unit_price, qty, line_total) VALUES (gen_random_uuid(), '${o.orderId}', '${id}', 'Gula Pasir', 'kg', 14000, 1, 14000)`,
  );
  const cur = await (await request.get(`${API}/seller/products/${id}`, { headers: auth(store.seller) })).json();
  const p = cur.data.product ?? cur.data;
  const put = await request.put(`${API}/seller/products/${id}`, {
    headers: auth(store.seller),
    data: { name: p.name, description: p.description, category_id, price: 16000, unit: p.unit, qty_step: p.qty_step, min_qty: p.min_qty, track_stock: p.track_stock, stock: p.stock, status: 'ACTIVE', media_ids: p.images.map((i: { media_id: string }) => i.media_id) },
  });
  expect(put.status(), await put.text()).toBe(200);
  expect(sql(`SELECT price FROM products WHERE id='${id}'`)).toBe('16000');
  expect(sql(`SELECT unit_price FROM order_items WHERE order_id='${o.orderId}'`)).toBe('14000');
});

// catalog-products-E04
test('E04 foto ke-6 ditolak: Maksimal 5 foto', async ({ request }) => {
  const { store, category_id } = await setup(request);
  const photos: string[] = [];
  for (let i = 0; i < 6; i++) photos.push(await productPhoto(request, store));
  const res = await request.post(`${API}/seller/products`, {
    headers: auth(store.seller),
    data: await productBody(request, store, { category_id, media_ids: photos }),
  });
  await expectError(res, 400, 'VALIDATION_ERROR', 'Maksimal 5 foto.');
});

// catalog-products-M01
test('M01 token buyer di POST /seller/products: 403, tidak ada produk', async ({ request }) => {
  const buyer = await registerBuyer(request);
  const res = await request.post(`${API}/seller/products`, { headers: { ...buyer.headers, Authorization: `Bearer ${buyer.access_token}` }, data: {} });
  expect(res.status(), await res.text()).toBe(403);
});

// catalog-products-M02
test('M02 penjual A mengubah produk penjual B: 404, B utuh', async ({ request }) => {
  const a = await setup(request);
  const b = await setup(request);
  const idB = await createProduct(request, b.store, { category_id: b.category_id, name: 'Milik B', price: 11000 });
  const res = await request.put(`${API}/seller/products/${idB}`, {
    headers: auth(a.store.seller),
    data: await productBody(request, a.store, { category_id: a.category_id, name: 'Dibajak', price: 1000 }),
  });
  await expectError(res, 404, 'NOT_FOUND');
  expect(sql(`SELECT name || ':' || price FROM products WHERE id='${idB}'`)).toBe('Milik B:11000');
});

// catalog-products-M04
test('M04 body berisi store_id: 400 field tidak dikenal', async ({ request }) => {
  const { store, category_id } = await setup(request);
  const res = await request.post(`${API}/seller/products`, {
    headers: auth(store.seller),
    data: { ...(await productBody(request, store, { category_id })), store_id: randomUUID() },
  });
  expect(res.status(), await res.text()).toBe(400);
  expect(sql(`SELECT count(*) FROM products WHERE store_id='${store.storeId}'`)).toBe('0');
});
