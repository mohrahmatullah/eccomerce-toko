import { test, expect } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { API, clientHeaders, effectCount } from '../../support/api';

// platform-foundation-C10: dua kali kirim dengan key + payload sama -> respons sama, Idempotent-Replay, satu efek.
test('C10 pengulangan mengembalikan hasil sama dan satu efek', async ({ request }) => {
  const label = `c10-${randomUUID()}`;
  const headers = { ...clientHeaders(), 'Idempotency-Key': randomUUID(), 'X-Test-User': randomUUID() };
  const first = await request.post(`${API}/_test/effects`, { headers, data: { label } });
  const second = await request.post(`${API}/_test/effects`, { headers, data: { label } });
  expect(first.status()).toBe(second.status());
  expect(await first.json()).toMatchObject({ data: (await second.json()).data });
  expect(second.headers()['idempotent-replay']).toBe('true');
  expect(await effectCount(request, label)).toBe(1);
});

test('C10 Idempotency-Key wajib dan harus UUID', async ({ request }) => {
  const h = { ...clientHeaders(), 'X-Test-User': randomUUID() };
  const missing = await request.post(`${API}/_test/effects`, { headers: h, data: { label: 'x' } });
  expect(missing.status()).toBe(400);
  expect((await missing.json()).error.code).toBe('VALIDATION_ERROR');
  const bad = await request.post(`${API}/_test/effects`, { headers: { ...h, 'Idempotency-Key': 'bukan-uuid' }, data: { label: 'x' } });
  expect(bad.status()).toBe(400);
});
