import { expect, test } from '@playwright/test';
import { API, makeAdmin, registerSeller, sql } from '../../support/api';
import { auth, createStore, integrity, onboardingPayload } from '../../support/stores';

// Spec SERIAL (project `api-global`, setelah `api`): mengubah state proses/global (jam proses, service_areas aktif)
// yang akan mengganggu tes paralel lain. Project `chromium` menunggu project ini.
test.describe.configure({ mode: 'serial' });

/**
 * Spec serial berjalan tepat setelah tes yang mematikan Redis (gps-integrity E08); kebijakan OTP fail-closed
 * bisa menjawab 429 sesaat setelah itu. Ulangi pendek, bukan sleep tetap.
 */
async function seller(request: import('@playwright/test').APIRequestContext) {
  let last: unknown;
  for (let i = 0; i < 6; i++) {
    try {
      return await registerSeller(request);
    } catch (e) {
      last = e;
      await new Promise((r) => setTimeout(r, 1000));
    }
  }
  throw last;
}

/** Geser jam proses (hook E2E_TEST_HOOKS). */
const shiftClock = (request: import('@playwright/test').APIRequestContext, seconds: number) =>
  request.post('/__test__/clock/advance', { data: { seconds } });

// store-onboarding-kyc-N04: titik di luar poligon aktif ditolak, toko tidak tersimpan
test('N04 titik toko di luar service_areas aktif: 422 OUT_OF_SERVICE_AREA, tanpa toko', async ({ request }) => {
  const owner = await seller(request);
  const payload = await onboardingPayload(request, owner); // Jakarta
  const id = sql(
    `INSERT INTO service_areas (id, name, area, is_active) VALUES (gen_random_uuid(), 'e2e-n04', ` +
      `ST_GeogFromText('MULTIPOLYGON(((112.6 -7.3,112.8 -7.3,112.8 -7.2,112.6 -7.2,112.6 -7.3)))'), true) RETURNING id`,
  ).split('\n')[0];
  try {
    const res = await request.post(`${API}/seller/store/onboarding`, {
      headers: { ...auth(owner), ...integrity },
      data: payload,
    });
    expect(res.status(), await res.text()).toBe(422);
    const body = await res.json();
    expect(body.error.code).toBe('OUT_OF_SERVICE_AREA');
    expect(body.error.message).toBe('Lokasi toko di luar wilayah layanan.');
    expect(sql(`SELECT count(*) FROM stores WHERE owner_id='${owner.user.id}'`)).toBe('0');
  } finally {
    sql(`DELETE FROM service_areas WHERE id='${id}'`);
  }
});

// store-onboarding-kyc-M04: URL bertanda tangan 60 dtk tidak berlaku setelah kedaluwarsa (jam palsu)
test('M04 URL dokumen KYC kedaluwarsa ditolak storage; URL baru berhasil', async ({ request }) => {
  const admin = await makeAdmin(request, 'OPS_ADMIN');
  const s = await createStore(request);
  const url = `${API}/admin/stores/${s.storeId}/documents/KTP/url`;
  const fresh = await request.get(url, { headers: admin.session });
  expect(fresh.status(), await fresh.text()).toBe(200);
  const okUrl = (await fresh.json()).data.url as string;
  expect((await request.get(okUrl)).status()).toBe(200); // dalam masa berlaku

  // Jam proses mundur 120 dtk: URL yang diterbitkan bertanda waktu 120 dtk lalu (> TTL 60 dtk) menurut storage.
  expect((await shiftClock(request, -120)).status()).toBe(200);
  let stale: string;
  try {
    const res = await request.get(url, { headers: admin.session });
    expect(res.status(), await res.text()).toBe(200);
    stale = (await res.json()).data.url;
  } finally {
    expect((await shiftClock(request, 120)).status()).toBe(200);
  }
  const rejected = await request.get(stale);
  expect(rejected.status()).toBeGreaterThanOrEqual(400);
  expect(rejected.status()).toBeLessThan(500);

  // Admin meminta URL baru dan berhasil.
  const again = await request.get(url, { headers: admin.session });
  expect((await request.get((await again.json()).data.url)).status()).toBe(200);
});
