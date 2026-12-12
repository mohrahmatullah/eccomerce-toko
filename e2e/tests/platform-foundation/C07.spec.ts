import { test, expect } from '@playwright/test';
import { API, clientHeaders } from '../../support/api';

// platform-foundation-C07: /public/config berisi opsi radius seed, versi minimum, mode pemeliharaan, URL ToS.
test('C07 konfigurasi publik', async ({ request }) => {
  const res = await request.get(`${API}/public/config`, { headers: clientHeaders() });
  expect(res.status()).toBe(200);
  const { data } = await res.json();
  expect(data.buyer_radius_options_m).toEqual([1000, 3000, 5000, 10000]);
  expect(data.min_app_version).toEqual({ buyer: '1.0.0', seller: '1.0.0' });
  expect(data.maintenance_mode).toBe(false);
  expect(data.tos_url).toMatch(/^https?:\/\//);
  expect(Object.keys(data).sort()).toEqual(['buyer_radius_options_m', 'dpo_contact', 'maintenance_mode', 'min_app_version', 'privacy_version', 'tos_url', 'tos_version']);
});

test('C07 /public/stats dan /public/categories tanpa autentikasi', async ({ request }) => {
  const stats = await request.get(`${API}/public/stats`, { headers: clientHeaders() });
  expect(stats.status()).toBe(200);
  const s = (await stats.json()).data;
  expect(Number.isInteger(s.active_stores)).toBe(true);
  expect(Number.isInteger(s.completed_orders)).toBe(true);
  const cats = await request.get(`${API}/public/categories`, { headers: clientHeaders() });
  expect(cats.status()).toBe(200);
  const tree = (await cats.json()).data as Array<{ slug: string; children: unknown[] }>;
  expect(tree.length).toBeGreaterThan(0);
  expect(tree[0]).toHaveProperty('children');
});
