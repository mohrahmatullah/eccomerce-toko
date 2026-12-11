// hardening-release 7.1: fixture lintas-modul `world` (design.md "Fixture"): satu akun per role admin, dua pembeli,
// dua penjual dengan toko ACTIVE, pesanan di tiap status utama (satu dengan PIN aktif) dan pesanan terminal.
// Dibangun di atas helper per-modul agar satu sumber kebenaran; setiap pemanggilan membuat data baru (tanpa data bersama).
import type { APIRequestContext } from '@playwright/test';
import { makeAdmin, seedOrder, type AdminAccount } from '../support/api';
import { advance, place, world as storeWorld, type Placed, type World as StoreWorld } from './orders';

export type AdminRole = 'SUPER_ADMIN' | 'OPS_ADMIN' | 'DISPUTE_MEDIATOR' | 'SUPPORT_VIEWER';
export const ADMIN_ROLES: AdminRole[] = ['SUPER_ADMIN', 'OPS_ADMIN', 'DISPUTE_MEDIATOR', 'SUPPORT_VIEWER'];

export interface FullWorld {
  /** Dua penjual masing-masing dengan toko ACTIVE (A dipakai untuk pesanan di bawah). */
  storeA: StoreWorld;
  storeB: StoreWorld;
  /** Setiap pesanan punya pembeli baru; `otherBuyer` memesan dari toko B (untuk uji lintas-pemilik). */
  orders: {
    pending: Placed;
    accepted: Placed;
    preparing: Placed;
    /** OUT_FOR_DELIVERY: PIN serah terima aktif. */
    outForDelivery: Placed;
    /** Pembeli B, toko B. */
    otherBuyer: Placed;
  };
  /** Pesanan terminal disemai langsung ke DB (INSERT tidak memicu trigger transisi). */
  terminal: { completedId: string; cancelledId: string };
  admins: Record<AdminRole, AdminAccount>;
}

export async function fullWorld(request: APIRequestContext): Promise<FullWorld> {
  const storeA = await storeWorld(request, { stock: 50 });
  const storeB = await storeWorld(request, { stock: 50 });
  const pending = await place(request, storeA);
  const accepted = await place(request, storeA);
  await advance(request, storeA, accepted, 'ACCEPTED');
  const preparing = await place(request, storeA);
  await advance(request, storeA, preparing, 'PREPARING');
  const outForDelivery = await place(request, storeA);
  await advance(request, storeA, outForDelivery, 'OUT_FOR_DELIVERY');
  const otherBuyer = await place(request, storeB);
  const buyerId = pending.buyer.user.id;
  const completed = seedOrder(buyerId, 'COMPLETED');
  const cancelled = seedOrder(buyerId, 'CANCELLED_BY_BUYER');
  const admins = {} as Record<AdminRole, AdminAccount>;
  for (const role of ADMIN_ROLES) admins[role] = await makeAdmin(request, role);
  return {
    storeA,
    storeB,
    orders: { pending, accepted, preparing, outForDelivery, otherBuyer },
    terminal: { completedId: completed.orderId, cancelledId: cancelled.orderId },
    admins,
  };
}
