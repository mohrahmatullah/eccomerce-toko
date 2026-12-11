// buyer-profile-reviews-privacy 8.1: pesanan selesai, ulasan, ekspor, dan helper job per tes (tanpa data bersama).
import { expect, type APIRequestContext } from '@playwright/test';
import { API, bearer, clientHeaders, sql } from '../support/api';
import { act, advance, buyerHeaders, pinOf, place, sellerFix, type Placed, type World } from './orders';
import { delivered, type Delivered } from './disputes';

export { delivered, type Delivered };

/** Pesanan `DELIVERED_PAID` baru pada toko yang sama (pembeli baru), lewat jalur sungguhan. */
export async function deliveredIn(request: APIRequestContext, w: World, qty = 1): Promise<Delivered> {
  const p = await place(request, w, qty);
  await advance(request, w, p, 'OUT_FOR_DELIVERY');
  const { pin } = await pinOf(request, p);
  const r = await act(request, w, p.id, 'deliver', { pin, gps: sellerFix(w.d, 60) });
  expect(r.status(), await r.text()).toBe(200);
  return { w, p };
}

export const review = (request: APIRequestContext, p: Placed, data: Record<string, unknown>) =>
  request.post(`${API}/buyer/orders/${p.id}/review`, { headers: buyerHeaders(p), data });

export const reviewCount = (orderId: string): number =>
  Number(sql(`SELECT count(*) FROM reviews WHERE order_id='${orderId}'`));

export const storeRating = (storeId: string): { avg: string; count: number } => {
  const [avg, count] = sql(`SELECT coalesce(rating_avg::text,''), rating_count FROM stores WHERE id='${storeId}'`).split('|');
  return { avg, count: Number(count) };
};

/** Ulasan baru dan id-nya. */
export async function reviewed(request: APIRequestContext, d: Delivered, rating = 4, comment = 'Segar dan cepat'): Promise<string> {
  const r = await review(request, d.p, { rating, comment });
  expect(r.status(), await r.text()).toBe(201);
  return (await r.json()).data.id;
}

/** Header pembeli dengan versi aplikasi tertentu (X-App-Version). */
export const withVersion = (token: string, version: string): Record<string, string> => ({
  ...clientHeaders({ version }),
  ...bearer(token),
});

/** Menjalankan job (dedupe_key `<jenis>:<kunci>`) sekarang dan menunggu hasil akhirnya. */
export async function runNow(dedupeKey: string): Promise<string> {
  sql(`UPDATE jobs SET run_at = now() - interval '1 second' WHERE dedupe_key='${dedupeKey}'`);
  const deadline = Date.now() + 30_000;
  for (;;) {
    const s = sql(`SELECT status FROM jobs WHERE dedupe_key='${dedupeKey}'`);
    if (s && s !== 'PENDING' && s !== 'RUNNING') return s;
    if (Date.now() > deadline) throw new Error(`job ${dedupeKey} tidak selesai: ${s}`);
    await new Promise((r) => setTimeout(r, 300));
  }
}

/** Meminta ekspor dan menunggu READY; mengembalikan { id, body } (isi JSON diunduh dari URL bertanda tangan). */
export async function exportReady(request: APIRequestContext, headers: Record<string, string>) {
  const q = await request.post(`${API}/me/export`, { headers });
  expect(q.status(), await q.text()).toBe(202);
  const id = (await q.json()).data.id as string;
  const deadline = Date.now() + 30_000;
  for (;;) {
    const r = await request.get(`${API}/me/export/${id}`, { headers });
    const d = (await r.json()).data;
    if (d.status === 'READY') {
      const file = await fetch(d.download_url);
      expect(file.status).toBe(200);
      return { id, body: await file.json() };
    }
    if (d.status === 'FAILED' || Date.now() > deadline) throw new Error(`ekspor ${id}: ${JSON.stringify(d)}`);
    await new Promise((r) => setTimeout(r, 400));
  }
}
