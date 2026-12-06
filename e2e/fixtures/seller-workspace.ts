// seller-landing-dashboard 6.1: penjual+toko, pesanan hari ini, outbox FCM, strike, mock statistik dan emulasi jaringan.
import { type APIRequestContext, type BrowserContext, type Page } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { registerBuyer, sql, type Registered } from '../support/api';
import { world, type World } from './orders';

/** Penjual dengan toko ACTIVE (pusat acak). */
export const sellerWithStore = (request: APIRequestContext): Promise<World> => world(request);

/** Order langsung ke DB (INSERT tidak memicu trigger) pada toko `store`, total 30.000. */
export function seedOrder(store: string, buyerId: string, status: string, delivered = false): string {
  const id = randomUUID();
  sql(
    `INSERT INTO orders (id, order_code, short_code, buyer_id, store_id, status, subtotal_amount, delivery_fee, total_amount, recipient_name, recipient_phone, address_text, delivery_point, buyer_gps_point, store_point_snapshot, store_radius_snapshot_m, distance_m, idempotency_key, delivered_at) ` +
      `SELECT '${id}', 'DDK-W-' || substr(md5(random()::text),1,10), substr(md5(random()::text),1,8), '${buyerId}', '${store}', '${status}', 27000, 3000, 30000, 'B', '+6281200000001', 'Jl', location, location, location, 3000, 100, gen_random_uuid(), ${delivered ? 'now()' : 'NULL'} FROM stores WHERE id='${store}'`,
  );
  return id;
}

/** Skenario dasbor design.md: 1 DELIVERED_PAID (Rp30.000), 1 PENDING_SELLER, 1 AUTO_CANCELLED. */
export async function dashboardFixture(request: APIRequestContext): Promise<World> {
  const w = await sellerWithStore(request);
  const b = await registerBuyer(request);
  seedOrder(w.store, b.user.id, 'DELIVERED_PAID', true);
  seedOrder(w.store, b.user.id, 'PENDING_SELLER');
  seedOrder(w.store, b.user.id, 'AUTO_CANCELLED');
  return w;
}

export function seedStrikes(sellerId: string, n: number): void {
  for (let i = 0; i < n; i++)
    sql(
      `INSERT INTO strikes (id, target, user_id, code, points, expires_at, created_by) VALUES (gen_random_uuid(), 'SELLER', '${sellerId}', 'SELLER_TIMEOUT', 1, now() + interval '60 days', 'SYSTEM')`,
    );
}

/** Baris outbox FCM milik penjual (satu per `n`, template berbeda agar tidak diringkas). */
export function seedNotifications(sellerId: string, templates = ['order_baru_penjual', 'pengingat_pesanan']): string[] {
  return templates.map((t, i) => {
    const id = randomUUID();
    sql(
      `INSERT INTO notification_outbox (id, channel, to_user_id, to_address, template, params, created_at) VALUES ('${id}', 'FCM', '${sellerId}', 'tok-${i}', '${t}', '{}', now() - interval '${i} minutes')`,
    );
    return id;
  });
}

export const readCount = (sellerId: string): number =>
  Number(sql(`SELECT count(*) FROM notification_reads WHERE user_id='${sellerId}'`));

export const mockStats = (page: Page | BrowserContext, active = 1200, completed = 34500) =>
  page.route('**/api/v1/public/stats', (r) =>
    r.fulfill({ json: { data: { active_stores: active, completed_orders: completed }, meta: { request_id: randomUUID() } } }),
  );

export const failStats = (page: Page | BrowserContext) =>
  page.route('**/api/v1/public/stats', (r) =>
    r.fulfill({ status: 503, json: { error: { code: 'SERVICE_UNAVAILABLE', message: 'x' } } }),
  );

/** Emulasi jaringan 4G [DERIVED]: 1,6 Mbps turun, 750 Kbps naik, RTT 150 ms (profil "Slow 4G" Lighthouse). */
export const NETWORK_4G = { offline: false, latency: 150, downloadThroughput: (1.6 * 1024 * 1024) / 8, uploadThroughput: (750 * 1024) / 8 };
export async function emulate4g(page: Page): Promise<void> {
  const cdp = await page.context().newCDPSession(page);
  await cdp.send('Network.enable');
  await cdp.send('Network.emulateNetworkConditions', NETWORK_4G);
}

