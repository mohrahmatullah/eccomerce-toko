// store-onboarding-kyc 8.1: pembuat toko per tes lewat API (presign + unggah + onboarding), tanpa data bersama.
import { expect, type APIRequestContext } from '@playwright/test';
import { randomInt } from 'node:crypto';
import { API, bearer, registerSeller, type AdminAccount, type Registered } from './api';
import { uploadValid } from './media';
import { jpeg } from '../fixtures/media';
import { fix, STUB } from './gps';

/** Header integritas mode STUB untuk rute yang memakai GpsGuard. */
export const integrity = { 'X-Integrity-Token': STUB.ok };

/** NIK sah dan unik: provinsi 31, tanggal lahir 01-01-90, 4 digit serial acak. */
export const uniqueNik = (): string => `317301${'0101' + '90'}${String(randomInt(0, 10000)).padStart(4, '0')}`.slice(0, 16);

export const auth = (u: Registered): Record<string, string> => ({ ...u.headers, ...bearer(u.access_token) });

export interface TestStore {
  seller: Registered;
  storeId: string;
  nik: string;
}

export async function onboardingPayload(request: APIRequestContext, seller: Registered, nik = uniqueNik()) {
  const file = jpeg({ padTo: 40_000 });
  const [ktp, selfie_ktp, store_front] = await Promise.all([
    uploadValid(request, 'seller', seller, 'KTP', 'image/jpeg', file),
    uploadValid(request, 'seller', seller, 'SELFIE', 'image/jpeg', file),
    uploadValid(request, 'seller', seller, 'STORE', 'image/jpeg', file),
  ]);
  return {
    name: 'Warung Uji E2E',
    description: 'Sayur segar',
    address_text: 'Jl. Mawar 5',
    location: fix({ lat: -6.1865, lng: 106.8341 }),
    radius_m: 1500,
    ktp_nik: nik,
    media: { ktp, selfie_ktp, store_front },
    accept_partner_terms: true,
  };
}

/** Penjual baru + toko berstatus PENDING_REVIEW. */
export async function createStore(request: APIRequestContext): Promise<TestStore> {
  const seller = await registerSeller(request);
  const nik = uniqueNik();
  const res = await request.post(`${API}/seller/store/onboarding`, {
    headers: { ...auth(seller), ...integrity },
    data: await onboardingPayload(request, seller, nik),
  });
  expect(res.status(), await res.text()).toBe(201);
  return { seller, storeId: (await res.json()).data.store_id, nik };
}

/** Toko ACTIVE: dibuat lalu disetujui OPS_ADMIN lewat API. */
export async function createActiveStore(request: APIRequestContext, admin: AdminAccount): Promise<TestStore> {
  const s = await createStore(request);
  const res = await request.post(`${API}/admin/stores/${s.storeId}/approve`, { headers: admin.session, data: {} });
  expect(res.status(), await res.text()).toBe(200);
  return s;
}
