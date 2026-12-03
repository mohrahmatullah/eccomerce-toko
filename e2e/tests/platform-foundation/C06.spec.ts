import { test, expect } from '@playwright/test';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { ROOT, cli } from '../../support/api';

// platform-foundation-C06: GET /openapi.json identik dengan openapi/openapi.json; generator tidak menghasilkan selisih.
const FILE = path.join(ROOT, 'openapi', 'openapi.json');

test('C06 /openapi.json identik dengan berkas', async ({ request }) => {
  const res = await request.get('/openapi.json');
  expect(res.status()).toBe(200);
  expect(JSON.parse(await res.text())).toEqual(JSON.parse(readFileSync(FILE, 'utf8')));
});

test('C06 generator tidak menghasilkan selisih', () => {
  const generated = cli(['openapi']);
  expect(generated.trim()).toBe(readFileSync(FILE, 'utf8').trim());
});

test('C06 tipe bersama tercantum', () => {
  const spec = JSON.parse(readFileSync(FILE, 'utf8'));
  const schemas = Object.keys(spec.components.schemas);
  for (const s of ['GeoPoint', 'GpsFix', 'OrderStatus', 'ApiError']) expect(schemas).toContain(s);
  expect(spec.components.schemas.OrderStatus.enum).toHaveLength(13);
});
