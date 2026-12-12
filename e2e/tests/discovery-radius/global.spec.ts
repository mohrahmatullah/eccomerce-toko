import { test, expect } from '@playwright/test';
import { API, registerBuyer, sql, ROOT } from '../../support/api';
import { auth } from '../../support/stores';
import fs from 'node:fs';
import path from 'node:path';

// discovery-radius-C07: 1 permintaan pada seed 5.000 toko < 300 ms. Berjalan SERIAL (project api-global):
// seed beban memengaruhi pusat Jakarta sehingga tidak boleh berbarengan dengan tes lain.
test('C07 satu permintaan discovery pada seed 5.000 toko < 300 ms', async ({ request }) => {
  sql(fs.readFileSync(path.join(ROOT, 'e2e/fixtures/load/seed-stores.sql'), 'utf8'));
  expect(Number(sql("SELECT count(*) FROM stores WHERE status='ACTIVE'"))).toBeGreaterThanOrEqual(5000);
  const b = await registerBuyer(request);
  const url2 = `${API}/buyer/discover/stores?lat=-6.2&lng=106.8&radius_m=5000`;
  await request.get(url2, { headers: auth(b) }); // pemanasan
  const t0 = Date.now();
  const res = await request.get(url2, { headers: auth(b) });
  const ms = Date.now() - t0;
  expect(res.status(), await res.text()).toBe(200);
  expect((await res.json()).data.length).toBeGreaterThan(0);
  expect(ms, `waktu ${ms} ms`).toBeLessThan(300);
});
