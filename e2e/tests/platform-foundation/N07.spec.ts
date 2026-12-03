import { test, expect } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { API, clientHeaders, expectError, effectCount } from '../../support/api';

// platform-foundation-N07: key sama, payload beda -> 422 IDEMPOTENCY_KEY_REUSED, state tidak berubah.
test('N07 payload berbeda dengan key sama ditolak', async ({ request }) => {
  const a = `n07a-${randomUUID()}`;
  const b = `n07b-${randomUUID()}`;
  const headers = { ...clientHeaders(), 'Idempotency-Key': randomUUID(), 'X-Test-User': randomUUID() };
  expect((await request.post(`${API}/_test/effects`, { headers, data: { label: a } })).status()).toBe(200);
  const res = await request.post(`${API}/_test/effects`, { headers, data: { label: b } });
  await expectError(res, 422, 'IDEMPOTENCY_KEY_REUSED', 'Kunci idempotensi sudah dipakai untuk permintaan lain.');
  expect(await effectCount(request, b)).toBe(0);
  expect(await effectCount(request, a)).toBe(1);
});

test('N07 pengguna berbeda dengan key sama tidak saling mempengaruhi', async ({ request }) => {
  const label = `n07c-${randomUUID()}`;
  const key = randomUUID();
  for (let i = 0; i < 2; i++) {
    const h = { ...clientHeaders(), 'Idempotency-Key': key, 'X-Test-User': randomUUID() };
    expect((await request.post(`${API}/_test/effects`, { headers: h, data: { label } })).status()).toBe(200);
  }
  expect(await effectCount(request, label)).toBe(2);
});
