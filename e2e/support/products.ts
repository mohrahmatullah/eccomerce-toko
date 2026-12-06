// catalog-products 7.1: pembuat kategori dan produk per tes lewat API/DB, tanpa data bersama.
import { expect, type APIRequestContext } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { API, sql, type AdminAccount } from './api';
import { uploadValid } from './media';
import { jpeg } from '../fixtures/media';
import { auth, type TestStore } from './stores';

/** Kategori lewat API admin; mengembalikan id. */
export async function createCategory(
  request: APIRequestContext,
  admin: AdminAccount,
  body: { name?: string; parent_id?: string; is_prohibited?: boolean } = {},
): Promise<string> {
  const res = await request.post(`${API}/admin/categories`, {
    headers: admin.session,
    data: { name: body.name ?? `Kategori ${randomUUID().slice(0, 8)}`, ...body },
  });
  expect(res.status(), await res.text()).toBe(201);
  return (await res.json()).data.id;
}

/** Foto produk sah (terverifikasi) milik penjual. */
export function productPhoto(request: APIRequestContext, s: TestStore): Promise<string> {
  return uploadValid(request, 'seller', s.seller, 'PRODUCT', 'image/jpeg', jpeg({ padTo: 30_000 }));
}

/** Foto yang tidak lolos verifikasi (baris media belum `verified_at`). */
export function unverifiedPhoto(s: TestStore): string {
  const id = randomUUID();
  sql(
    `INSERT INTO media_files (id, owner_id, purpose, object_key, mime_type, size_bytes) VALUES ('${id}', '${s.seller.user.id}', 'PRODUCT', 'p/${id}', 'image/jpeg', 1000)`,
  );
  return id;
}

export interface ProductOpts {
  name?: string;
  price?: number;
  unit?: string;
  stock?: number;
  track_stock?: boolean;
  status?: string;
  qty_step?: number;
  media_ids?: string[];
  category_id: string;
}

export async function productBody(request: APIRequestContext, s: TestStore, o: ProductOpts) {
  return {
    name: o.name ?? `Tomat ${randomUUID().slice(0, 6)}`,
    description: 'Segar',
    category_id: o.category_id,
    price: o.price ?? 12000,
    unit: o.unit ?? 'kg',
    qty_step: o.qty_step ?? 1,
    min_qty: o.qty_step ?? 1,
    track_stock: o.track_stock ?? true,
    stock: o.stock ?? 10,
    status: o.status ?? 'ACTIVE',
    media_ids: o.media_ids ?? [await productPhoto(request, s)],
  };
}

/** Membuat produk lewat API penjual; mengembalikan id. */
export async function createProduct(request: APIRequestContext, s: TestStore, o: ProductOpts): Promise<string> {
  const res = await request.post(`${API}/seller/products`, {
    headers: auth(s.seller),
    data: await productBody(request, s, o),
  });
  expect(res.status(), await res.text()).toBe(201);
  return (await res.json()).data.product.id;
}
