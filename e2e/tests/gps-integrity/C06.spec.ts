import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, setSetting, sql } from '../../support/api';
import { CHECK, GUARDED, JAKARTA, STUB, SURABAYA, check, composeRedis, events, expectIntegrity, expectMock, fix, post, redisCli } from '../../support/gps';
void [expectError, registerSeller, setSetting, sql, CHECK, GUARDED, JAKARTA, STUB, SURABAYA, check, composeRedis, events, expectIntegrity, expectMock, fix, post, redisCli, expect];
const actor = (r: Awaited<ReturnType<typeof registerBuyer>>) => ({ ...r, auth: { ...r.headers, Authorization: `Bearer ${r.access_token}` } });
const newBuyer = async (request: Parameters<typeof registerBuyer>[0]) => actor(await registerBuyer(request));
const newSeller = async (request: Parameters<typeof registerSeller>[0]) => actor(await registerSeller(request));

// gps-integrity-C06
test('C06 lima pemeriksaan: tanpa baris lokasi, Redis TTL <= 600', async ({ request }) => {
  const b = await newBuyer(request);
  for (let i = 0; i < 5; i++) expect((await check(request, b, fix())).status()).toBe(200);
  expect(events(b.user.id)).toBe(0);
  const keys = redisCli('--scan', '--pattern', 'gps:last:*').split('\n').filter(Boolean);
  expect(keys.length).toBeGreaterThan(0);
  for (const k of keys.slice(0, 20)) expect(Number(redisCli('ttl', k))).toBeLessThanOrEqual(600);
});
