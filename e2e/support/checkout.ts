// cart-checkout-cod 7.1: toko, pembeli, alamat, keranjang, quote, dan order per tes (pusat acak, tanpa data bersama).
import { expect, type APIRequestContext } from '@playwright/test';
import { randomInt, randomUUID } from 'node:crypto';
import { API, registerBuyer, sql, type Registered } from './api';
import { auth } from './stores';
import { fix, STUB } from './gps';
import { centre, category, type Centre } from './discovery';

export const integrity = { 'X-Integrity-Token': STUB.ok };

/** Titik `m` meter di timur `c` (bujur disesuaikan lintang). */
export const east = (c: Centre, m: number): Centre => ({ lat: c.lat, lng: c.lng + m / (111_320 * Math.cos((c.lat * Math.PI) / 180)) });

export interface Shop {
  c: Centre;
  store: string;
  cat: string;
  tomat: string;
}

/** Toko ACTIVE buka 1 km timur pusat, radius 3 km, ongkir FLAT 3.000, minimum 15.000; Tomat 18.000/kg (step 0,5). */
export function shop(over: { distM?: number; radius?: number; min?: number; stock?: number } = {}): Shop {
  const c = centre();
  const owner = randomUUID();
  const store = randomUUID();
  sql(
    `INSERT INTO users (id, role, phone_e164, password_hash, full_name, status) VALUES ('${owner}', 'SELLER', '+62${randomInt(100000000, 999999999)}', 'x', 'Penjual Uji', 'ACTIVE')`,
  );
  sql(
    `INSERT INTO stores (id, owner_id, name, slug, address_text, location, delivery_radius_m, status, is_open_manual, fee_mode, fee_flat, min_order_amount) ` +
      `VALUES ('${store}', '${owner}', 'Toko ${store.slice(0, 6)}', 's-${store}', 'Jl. Uji 1', ` +
      `ST_Project(ST_SetSRID(ST_MakePoint(${c.lng}, ${c.lat}), 4326)::geography, ${over.distM ?? 1000}, radians(90))::geography, ` +
      `${over.radius ?? 3000}, 'ACTIVE', true, 'FLAT', 3000, ${over.min ?? 15000})`,
  );
  const cat = category();
  return { c, store, cat, tomat: product({ c, store, cat, tomat: '' }, 'Tomat', 18000, over.stock ?? 100) };
}

export function product(s: Pick<Shop, 'store' | 'cat'> & { c: Centre; tomat: string }, name: string, price: number, stock = 100): string {
  const id = randomUUID();
  sql(
    `INSERT INTO products (id, store_id, category_id, name, price, unit, qty_step, min_qty, track_stock, stock, status) ` +
      `VALUES ('${id}', '${s.store}', '${s.cat}', '${name}', ${price}, 'kg', 0.5, 0.5, true, ${stock}, 'ACTIVE')`,
  );
  return id;
}

export interface Buyer extends Registered {
  gps: ReturnType<typeof fix>;
}

/** Pembeli baru dengan profil tier NEW; GPS pertama = `at` (hindari lompatan antar-fix). */
export async function buyerAt(request: APIRequestContext, at: Centre, tier: 'NEW' | 'REGULAR' | 'TRUSTED' = 'NEW'): Promise<Buyer> {
  const b = await registerBuyer(request);
  sql(`INSERT INTO buyer_profiles (user_id, trust) VALUES ('${b.user.id}', '${tier}') ON CONFLICT (user_id) DO UPDATE SET trust='${tier}'`);
  return Object.assign(b, { gps: fix({ lat: at.lat, lng: at.lng }) });
}

const gpsNow = (b: Buyer, ageSecs = 5) => ({ ...b.gps, captured_at: new Date(Date.now() - ageSecs * 1000).toISOString() });

export async function addAddress(request: APIRequestContext, b: Registered, at: Centre, over: Record<string, unknown> = {}) {
  const res = await request.post(`${API}/buyer/addresses`, {
    headers: auth(b),
    data: { label: 'Rumah', recipient_name: 'Budi', recipient_phone: '+628123456789', address_text: 'Jl. Melati 12', lat: at.lat, lng: at.lng, ...over },
  });
  return res;
}

export async function addressId(request: APIRequestContext, b: Registered, at: Centre): Promise<string> {
  const res = await addAddress(request, b, at);
  expect(res.status(), await res.text()).toBe(201);
  return (await res.json()).data.id;
}

export const putItem = (request: APIRequestContext, b: Registered, product: string, data: Record<string, unknown>) =>
  request.put(`${API}/buyer/cart/items/${product}`, { headers: auth(b), data });

export const getCart = (request: APIRequestContext, b: Registered) => request.get(`${API}/buyer/cart`, { headers: auth(b) });

export const quote = (request: APIRequestContext, b: Buyer, addr: string, over: Record<string, unknown> = {}, ageSecs = 5) =>
  request.post(`${API}/buyer/checkout/quote`, { headers: { ...auth(b), ...integrity }, data: { address_id: addr, gps: gpsNow(b, ageSecs), ...over } });

export const order = (
  request: APIRequestContext,
  b: Buyer,
  quoteId: string,
  key: string | null = randomUUID(),
  over: Record<string, unknown> = {},
  ageSecs = 5,
) =>
  request.post(`${API}/buyer/orders`, {
    headers: { ...auth(b), ...integrity, ...(key ? { 'Idempotency-Key': key } : {}) },
    data: { quote_id: quoteId, gps: gpsNow(b, ageSecs), ...over },
  });

/** Pembeli dengan alamat di pusat, `qty` kg tomat di keranjang, dan quote. */
export async function ready(request: APIRequestContext, s: Shop, qty = 1.5, tier: 'NEW' | 'REGULAR' | 'TRUSTED' = 'NEW') {
  const b = await buyerAt(request, s.c, tier);
  const addr = await addressId(request, b, s.c);
  const r = await putItem(request, b, s.tomat, { qty });
  expect(r.status(), await r.text()).toBe(200);
  const q = await quote(request, b, addr);
  expect(q.status(), await q.text()).toBe(200);
  return { b, addr, quoteId: (await q.json()).data.quote_id as string };
}

export const ordersOf = (buyerId: string): number => Number(sql(`SELECT count(*) FROM orders WHERE buyer_id='${buyerId}'`));

/** Order langsung ke DB (INSERT tidak memicu trigger transisi) untuk batas aktif/harian. */
export function seedOrders(buyerId: string, storeId: string, n: number, status: string): void {
  for (let i = 0; i < n; i++) {
    sql(
      `INSERT INTO orders (id, order_code, short_code, buyer_id, store_id, status, subtotal_amount, delivery_fee, total_amount, recipient_name, recipient_phone, address_text, ` +
        `delivery_point, buyer_gps_point, store_point_snapshot, store_radius_snapshot_m, distance_m, idempotency_key) ` +
        `SELECT gen_random_uuid(), 'DDK-20260101-' || upper(substr(md5(gen_random_uuid()::text),1,4)), substr(md5(random()::text),1,8), '${buyerId}', '${storeId}', '${status}', 10000, 0, 10000, 'B', '+628123456789', 'Jl', ` +
        `s.location, s.location, s.location, 3000, 0, gen_random_uuid() FROM stores s WHERE s.id='${storeId}'`,
    );
  }
}
