// disputes-refunds 5.1: pesanan terkirim/gagal, bukti, pengajuan sengketa, dan panggilan mediator.
import { expect, type APIRequestContext, type APIResponse } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { API, makeAdmin, sql, type AdminAccount } from '../support/api';
import { uploadValid } from '../support/media';
import { jpeg } from './media';
import {
  act, advance, backdate, buyerHeaders, pinOf, place, sellerFix, sellerHeaders, world,
  type Placed, type World,
} from './orders';

export interface Delivered { w: World; p: Placed }

/** Pesanan `DELIVERED_PAID` lewat jalur sungguhan (accept -> dispatch -> PIN benar). */
export async function delivered(request: APIRequestContext, qty = 2): Promise<Delivered> {
  const w = await world(request, { stock: 20 });
  const p = await place(request, w, qty);
  await advance(request, w, p, 'OUT_FOR_DELIVERY');
  const { pin } = await pinOf(request, p);
  const r = await act(request, w, p.id, 'deliver', { pin, gps: sellerFix(w.d, 60) });
  expect(r.status(), await r.text()).toBe(200);
  return { w, p };
}

/** Pesanan `DELIVERY_FAILED` (T12) dengan bukti penjual. */
export async function failed(request: APIRequestContext): Promise<Delivered> {
  const w = await world(request, { stock: 20 });
  const p = await place(request, w, 1);
  await advance(request, w, p, 'OUT_FOR_DELIVERY');
  expect((await act(request, w, p.id, 'location', { gps: sellerFix(w.d, 80) })).status()).toBe(200);
  const photo = await uploadValid(request, 'seller', w.seller, 'DELIVERY_FAIL', 'image/jpeg', jpeg());
  backdate(p.id, 'seller_arrived_at', 16 * 60);
  const r = await act(request, w, p.id, 'delivery-failed', {
    gps: sellerFix(w.d, 80), note: 'Pembeli tidak ada di tempat', photo_media_id: photo, contact_attempts: 2,
  });
  expect(r.status(), await r.text()).toBe(200);
  return { w, p };
}

export const photo = (request: APIRequestContext, d: Delivered): Promise<string> =>
  uploadValid(request, 'buyer', d.p.buyer, 'DISPUTE_PHOTO', 'image/jpeg', jpeg({ padTo: 30_000 }));

export const total = (id: string): number => Number(sql(`SELECT total_amount FROM orders WHERE id='${id}'`));

/** POST `/buyer/orders/{id}/disputes` dengan Idempotency-Key. */
export const open = (request: APIRequestContext, d: Delivered, data: Record<string, unknown>, key = randomUUID()) =>
  request.post(`${API}/buyer/orders/${d.p.id}/disputes`, { headers: { ...buyerHeaders(d.p), 'Idempotency-Key': key }, data });

/** Sengketa DAMAGED baru (bukti 1 foto), mengembalikan id. */
export async function opened(request: APIRequestContext, d: Delivered, amount?: number): Promise<string> {
  const r = await open(request, d, {
    reason: 'DAMAGED', description: 'Telur pecah 4 butir', requested_amount: amount ?? total(d.p.id), media_ids: [await photo(request, d)],
  });
  expect(r.status(), await r.text()).toBe(201);
  return (await r.json()).data.id;
}

export const buyerCall = (request: APIRequestContext, d: Delivered, method: 'get' | 'post', path: string, data?: unknown) =>
  request[method](`${API}/buyer${path}`, { headers: buyerHeaders(d.p), ...(data === undefined ? {} : { data }) });

export const sellerCall = (request: APIRequestContext, d: Delivered, method: 'get' | 'post', path: string, data?: unknown) =>
  request[method](`${API}/seller${path}`, { headers: sellerHeaders(d.w), ...(data === undefined ? {} : { data }) });

export const mediator = (request: APIRequestContext): Promise<AdminAccount> => makeAdmin(request, 'DISPUTE_MEDIATOR');

export const adminCall = (request: APIRequestContext, a: AdminAccount, method: 'get' | 'post', path: string, data?: unknown) =>
  request[method](`${API}/admin${path}`, { headers: a.session, ...(data === undefined ? {} : { data }) });

export const jobStatus = (key: string): string => sql(`SELECT status FROM jobs WHERE dedupe_key='${key}'`);
export const disputeStatus = (id: string): string => sql(`SELECT status FROM disputes WHERE id='${id}'`);
export const ledgerStatus = (id: string): string => sql(`SELECT status FROM refund_ledger WHERE dispute_id='${id}'`);
export const data = async (r: APIResponse) => (await r.json()).data;
