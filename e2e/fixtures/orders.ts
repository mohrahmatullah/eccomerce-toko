// order-lifecycle-handover 6.1: toko, pembeli, pesanan dan helper aksi per tes (pusat acak, tanpa data bersama).
// Semua titik berada < 500 m satu sama lain, sehingga cek kecepatan GPS (lompatan > 500 m) tidak ikut menilai tes.
import { expect, type APIRequestContext, type APIResponse } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { API, registerSeller, sql, type Registered } from '../support/api';
import { auth } from '../support/stores';
import { fix } from '../support/gps';
import { centre, category, type Centre } from '../support/discovery';
import { addressId, buyerAt, east, integrity, order, putItem, quote, type Buyer } from '../support/checkout';

export interface World {
  seller: Registered;
  store: string;
  c: Centre; // titik toko
  d: Centre; // titik antar: 300 m di timur toko
  cat: string;
  tomat: string;
}

/** Toko ACTIVE milik penjual yang bisa login (token), radius 3 km, ongkir FLAT 3.000, produk Tomat. */
export async function world(request: APIRequestContext, over: { stock?: number; track?: boolean } = {}): Promise<World> {
  const seller = await registerSeller(request);
  const c = centre();
  const store = randomUUID();
  sql(
    `INSERT INTO stores (id, owner_id, name, slug, address_text, location, delivery_radius_m, status, is_open_manual, fee_mode, fee_flat, min_order_amount) ` +
      `VALUES ('${store}', '${seller.user.id}', 'Toko ${store.slice(0, 6)}', 's-${store}', 'Jl. Uji 1', ` +
      `ST_SetSRID(ST_MakePoint(${c.lng}, ${c.lat}), 4326)::geography, 3000, 'ACTIVE', true, 'FLAT', 3000, 10000)`,
  );
  const cat = category();
  const tomat = product(store, cat, over.stock ?? 20, over.track ?? true);
  return { seller, store, c, d: east(c, 300), cat, tomat };
}

export function product(store: string, cat: string, stock: number, track = true): string {
  const id = randomUUID();
  sql(
    `INSERT INTO products (id, store_id, category_id, name, price, unit, qty_step, min_qty, track_stock, stock, status) ` +
      `VALUES ('${id}', '${store}', '${cat}', 'Tomat', 18000, 'kg', 0.5, 0.5, ${track}, ${stock}, 'ACTIVE')`,
  );
  return id;
}

export interface Placed {
  id: string;
  buyer: Buyer;
  version: number;
}

/** Pembeli baru memesan `qty` kg tomat lewat checkout sungguhan (alamat di titik antar). */
export async function place(request: APIRequestContext, w: World, qty = 2, product = w.tomat): Promise<Placed> {
  const b = await buyerAt(request, w.d);
  const addr = await addressId(request, b, w.d);
  const r = await putItem(request, b, product, { qty });
  expect(r.status(), await r.text()).toBe(200);
  const q = await quote(request, b, addr);
  expect(q.status(), await q.text()).toBe(200);
  const o = await order(request, b, (await q.json()).data.quote_id);
  expect(o.status(), await o.text()).toBe(201);
  return { id: (await o.json()).data.order_id, buyer: b, version: 1 };
}

export const sellerHeaders = (w: World) => ({ ...auth(w.seller), ...integrity });
export const buyerHeaders = (p: Placed) => ({ ...auth(p.buyer), ...integrity });

/** POST ke `/seller/orders/{id}/{action}`. */
export const act = (request: APIRequestContext, w: World, id: string, action: string, data: Record<string, unknown> = {}) =>
  request.post(`${API}/seller/orders/${id}/${action}`, { headers: sellerHeaders(w), data });

export const buyerAct = (request: APIRequestContext, p: Placed, action: string, data: Record<string, unknown> = {}) =>
  request.post(`${API}/buyer/orders/${p.id}/${action}`, { headers: buyerHeaders(p), data });

/** Fix penjual `m` meter di timur titik toko (negatif = barat); `from` = titik acuan. */
export const sellerFix = (from: Centre, m = 0, over: Record<string, unknown> = {}) => {
  const p = east(from, m);
  return fix({ lat: p.lat, lng: p.lng, accuracy_m: 6, ...over });
};

export const status = (id: string): string => sql(`SELECT status FROM orders WHERE id='${id}'`);
export const stock = (productId: string): number => Number(sql(`SELECT stock FROM products WHERE id='${productId}'`));
export const strikes = (id: string, code: string): number =>
  Number(sql(`SELECT count(*) FROM strikes WHERE order_id='${id}' AND code='${code}'`));

/** Memundurkan timestamp pesanan alih-alih memajukan jam global (tes tetap paralel-aman). */
export const backdate = (id: string, column: string, seconds: number): void =>
  void sql(`UPDATE orders SET ${column} = now() - interval '${seconds} seconds' WHERE id='${id}'`);

/** Menjalankan job order sekarang juga, lalu menunggu worker menandainya selesai. */
export async function runJob(id: string, kind: string): Promise<string> {
  sql(`UPDATE jobs SET run_at = now() - interval '1 second' WHERE dedupe_key='${kind}:${id}'`);
  const deadline = Date.now() + 30_000;
  for (;;) {
    const s = sql(`SELECT status FROM jobs WHERE dedupe_key='${kind}:${id}'`);
    if (s && s !== 'PENDING' && s !== 'RUNNING') return s;
    if (Date.now() > deadline) throw new Error(`job ${kind} tidak selesai: ${s}`);
    await new Promise((r) => setTimeout(r, 300));
  }
}

/** Pesanan sampai `ACCEPTED`/`PREPARING`/`OUT_FOR_DELIVERY` lewat API (PIN asli diterbitkan server). */
export async function advance(
  request: APIRequestContext,
  w: World,
  p: Placed,
  to: 'ACCEPTED' | 'PREPARING' | 'OUT_FOR_DELIVERY',
): Promise<void> {
  let r: APIResponse = await act(request, w, p.id, 'accept', { version: p.version });
  expect(r.status(), await r.text()).toBe(200);
  if (to === 'ACCEPTED') return;
  r = await act(request, w, p.id, 'preparing');
  expect(r.status(), await r.text()).toBe(200);
  if (to === 'PREPARING') return;
  r = await act(request, w, p.id, 'dispatch', { gps: sellerFix(w.c, 40, { ageSecs: 110 }) });
  expect(r.status(), await r.text()).toBe(200);
}

/** PIN asli yang dilihat pembeli. */
export async function pinOf(request: APIRequestContext, p: Placed): Promise<{ pin: string; qr_payload: string }> {
  const r = await request.get(`${API}/buyer/orders/${p.id}/handover`, { headers: buyerHeaders(p) });
  expect(r.status(), await r.text()).toBe(200);
  return (await r.json()).data;
}
