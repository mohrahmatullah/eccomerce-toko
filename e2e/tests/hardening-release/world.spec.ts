import { test, expect } from '@playwright/test';
import { API, sql } from '../../support/api';
import { ADMIN_ROLES, fullWorld } from '../../fixtures/world';
import { pinOf } from '../../fixtures/orders';

// hardening-release 7.1: fixture `world` menghasilkan data yang dijanjikan design.md.
test('world: toko, pesanan per status, PIN aktif, terminal dan admin tiap role', async ({ request }) => {
  const w = await fullWorld(request);
  const st = (id: string) => sql(`SELECT status FROM orders WHERE id='${id}'`);
  expect(st(w.orders.pending.id)).toBe('PENDING_SELLER');
  expect(st(w.orders.accepted.id)).toBe('ACCEPTED');
  expect(st(w.orders.preparing.id)).toBe('PREPARING');
  expect(st(w.orders.outForDelivery.id)).toBe('OUT_FOR_DELIVERY');
  expect(st(w.terminal.completedId)).toBe('COMPLETED');
  expect(st(w.terminal.cancelledId)).toBe('CANCELLED_BY_BUYER');
  expect(sql(`SELECT count(*) FROM stores WHERE id IN ('${w.storeA.store}','${w.storeB.store}') AND status='ACTIVE'`)).toBe('2');
  expect((await pinOf(request, w.orders.outForDelivery)).pin).toMatch(/^\d{4,6}$/);
  expect(w.orders.otherBuyer.buyer.user.id).not.toBe(w.orders.pending.buyer.user.id);
  for (const role of ADMIN_ROLES) {
    const me = await request.get(`${API}/admin/orders`, { headers: w.admins[role].session });
    expect(me.status(), role).toBe(200);
  }
});
