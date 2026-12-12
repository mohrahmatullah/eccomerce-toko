import { test, expect } from '@playwright/test';
import { API, registerBuyer, registerSeller, sql } from '../../support/api';
import { auth, integrity } from '../../support/stores';
import { centre, here, storeAt } from '../../support/discovery';
import { place, world } from '../../fixtures/orders';

type Pt = { lat: number; lng: number };
const exact = (store: string): Pt => {
  const [lat, lng] = sql(`SELECT ST_Y(location::geometry) || ',' || ST_X(location::geometry) FROM stores WHERE id='${store}'`)
    .trim()
    .split(',')
    .map(Number);
  return { lat, lng };
};
const metres = (a: Pt, b: Pt): number =>
  Number(
    sql(
      `SELECT ST_Distance(ST_SetSRID(ST_MakePoint(${a.lng},${a.lat}),4326)::geography, ST_SetSRID(ST_MakePoint(${b.lng},${b.lat}),4326)::geography)`,
    ),
  );

// mobile-maps-C05: map_point dibulatkan, bukan titik persis, dan tanpa koordinat lain di kartu
test('C05 map_point dibulatkan ke kisi dan tidak membocorkan titik persis', async ({ request }) => {
  const b = await registerBuyer(request);
  const c = centre();
  const id = storeAt(c, 800, { name: 'Toko Peta' });
  const e = exact(id);
  const res = await request.get(`${API}/buyer/discover/stores?${here(c, '&radius_m=5000')}`, { headers: auth(b) });
  expect(res.status(), await res.text()).toBe(200);
  const card = (await res.json()).data.find((s: { id: string }) => s.id === id);
  expect(card).toBeTruthy();
  const mp = card.map_point as Pt;
  expect(mp).not.toEqual(e);
  expect(metres(e, mp)).toBeLessThan(75); // setengah diagonal sel 100 m
  const raw = JSON.stringify(card);
  expect(raw).not.toContain(String(e.lat));
  expect(raw).not.toContain('coordinates');
  expect(Object.keys(card).filter((k) => /lat|lng|location|point/.test(k))).toEqual(['map_point']);
});

// mobile-maps-N01: titik sama untuk permintaan berulang dari titik pembeli berbeda (tanpa jitter acak)
test('N01 map_point deterministik lintas permintaan', async ({ request }) => {
  const b = await registerBuyer(request);
  const c = centre();
  const id = storeAt(c, 700);
  const get = async (lat: number, lng: number) => {
    const r = await request.get(`${API}/buyer/discover/stores?lat=${lat}&lng=${lng}&radius_m=5000`, { headers: auth(b) });
    return (await r.json()).data.find((s: { id: string }) => s.id === id).map_point as Pt;
  };
  const a = await get(c.lat, c.lng);
  expect(await get(c.lat + 0.0005, c.lng + 0.0005)).toEqual(a);
  expect(await get(c.lat, c.lng)).toEqual(a);
});

// mobile-maps-N02: toko non-ACTIVE dan di luar radius tidak muncul
test('N02 toko SUSPENDED dan di luar radius tidak muncul di peta', async ({ request }) => {
  const b = await registerBuyer(request);
  const c = centre();
  const ok = storeAt(c, 500);
  const susp = storeAt(c, 300, { status: 'SUSPENDED' });
  const far = storeAt(c, 2000, { radius: 1000 });
  const res = await request.get(`${API}/buyer/discover/stores?${here(c, '&radius_m=5000')}`, { headers: auth(b) });
  const ids = (await res.json()).data.map((s: { id: string }) => s.id);
  expect(ids).toContain(ok);
  expect(ids).not.toContain(susp);
  expect(ids).not.toContain(far);
});

// mobile-maps-M01: penjual lain tidak dapat membaca pesanan (dan titiknya): 404
test('M01 pesanan toko lain dijawab 404 tanpa koordinat', async ({ request }) => {
  const w = await world(request);
  const p = await place(request, w);
  const stranger = await registerSeller(request);
  const res = await request.get(`${API}/seller/orders/${p.id}`, { headers: { ...auth(stranger), ...integrity } });
  expect(res.status()).toBe(404);
  expect(await res.text()).not.toMatch(/delivery_point|"lat"/);
});
