import { APIRequestContext } from '@playwright/test';
import { createHmac, randomUUID } from 'node:crypto';
import { seedOrder, sql } from '../support/api';

/** Stub Meta/FCM (`infra/stubs/meta-fcm.mjs`). */
export const STUB = process.env.E2E_STUB_URL ?? 'http://127.0.0.1:9100';
export const WA_APP_SECRET = 'e2e-wa-app-secret';
export const WA_VERIFY_TOKEN = 'e2e-verify-token';

export interface StubRequest {
  kind: 'wa' | 'fcm' | 'other';
  path: string;
  body: any;
}

export async function stubRequests(request: APIRequestContext): Promise<StubRequest[]> {
  return (await (await request.get(`${STUB}/__stub/requests`)).json()) as StubRequest[];
}

export async function setWaMode(request: APIRequestContext, wa: 'ok' | 'fail'): Promise<void> {
  await request.post(`${STUB}/__stub/mode`, { data: { wa } });
}

/** Worker berdenyut tiap 5 dtk; tunggu sampai `fn` mengembalikan nilai benar. */
export async function waitFor<T>(fn: () => T | Promise<T>, timeoutMs = 25_000, everyMs = 500): Promise<NonNullable<T>> {
  const end = Date.now() + timeoutMs;
  for (;;) {
    const v = await fn();
    if (v) return v as NonNullable<T>;
    if (Date.now() > end) throw new Error('waitFor: kondisi tidak terpenuhi tepat waktu');
    await new Promise((r) => setTimeout(r, everyMs));
  }
}

export function signWebhook(rawBody: string): string {
  return `sha256=${createHmac('sha256', WA_APP_SECRET).update(rawBody).digest('hex')}`;
}

export interface NotifyOrder {
  orderId: string;
  orderCode: string;
  sellerId: string;
  sellerPhone: string;
  fcmToken: string;
}

/** Order PENDING_SELLER milik penjual baru yang punya satu perangkat dengan token FCM. */
export function seedNotifyOrder(buyerId: string): NotifyOrder {
  const o = seedOrder(buyerId);
  const fcmToken = `fcm-e2e-${randomUUID()}`;
  sql(`UPDATE users SET status='ACTIVE' WHERE id='${o.sellerId}'`);
  sql(
    `INSERT INTO devices (id, user_id, device_fingerprint, platform, app_pkg, fcm_token) VALUES ('${randomUUID()}', '${o.sellerId}', 'fp-${randomUUID()}', 'android', 'com.daridanke.seller', '${fcmToken}')`,
  );
  return {
    orderId: o.orderId,
    orderCode: sql(`SELECT order_code FROM orders WHERE id='${o.orderId}'`),
    sellerId: o.sellerId,
    sellerPhone: sql(`SELECT phone_e164 FROM users WHERE id='${o.sellerId}'`),
    fcmToken,
  };
}

/** Baris outbox setara `order_created` (kontrak change order); dikirim worker sungguhan ke stub. */
export function enqueueOrderCreated(o: NotifyOrder): void {
  const wa = JSON.stringify({
    kode_pesanan: o.orderCode,
    jumlah_item: '3',
    total_tunai: 'Rp110.000',
    jarak_km: '1,5',
    batas_respons: '14.30',
    tautan: 'https://app.daridanke.id/o/abc',
  });
  const push = JSON.stringify({ order_id: o.orderId, status: 'PENDING_SELLER', version: 1 });
  sql(
    `INSERT INTO notification_outbox (id, channel, to_user_id, to_address, order_id, template, params) VALUES ` +
      `('${randomUUID()}', 'WHATSAPP', '${o.sellerId}', '${o.sellerPhone}', '${o.orderId}', 'order_baru_penjual', '${wa}'::jsonb), ` +
      `('${randomUUID()}', 'FCM', '${o.sellerId}', '${o.fcmToken}', '${o.orderId}', 'order_baru_penjual', '${push}'::jsonb)`,
  );
}

export const outboxStatus = (orderId: string, channel: string): string =>
  sql(`SELECT status FROM notification_outbox WHERE order_id='${orderId}' AND channel='${channel}'`);
