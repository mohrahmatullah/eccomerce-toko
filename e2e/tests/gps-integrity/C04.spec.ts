import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, setSetting, sql } from '../../support/api';
import { CHECK, GUARDED, JAKARTA, STUB, SURABAYA, check, composeRedis, events, expectIntegrity, expectMock, fix, post, redisCli } from '../../support/gps';
void [expectError, registerSeller, setSetting, sql, CHECK, GUARDED, JAKARTA, STUB, SURABAYA, check, composeRedis, events, expectIntegrity, expectMock, fix, post, redisCli, expect];
const actor = (r: Awaited<ReturnType<typeof registerBuyer>>) => ({ ...r, auth: { ...r.headers, Authorization: `Bearer ${r.access_token}` } });
const newBuyer = async (request: Parameters<typeof registerBuyer>[0]) => actor(await registerBuyer(request));
const newSeller = async (request: Parameters<typeof registerSeller>[0]) => actor(await registerSeller(request));

// gps-integrity-C04
test('C04 token valid diteruskan; nonce tercatat dengan TTL <= 180', async ({ request }) => {
  const b = await newBuyer(request);
  expect((await check(request, b, fix())).status()).toBe(200);
  const keys = redisCli('--scan', '--pattern', 'integ:nonce:*').split('\n').filter(Boolean);
  expect(keys.length).toBeGreaterThan(0);
  for (const k of keys.slice(0, 20)) {
    const ttl = Number(redisCli('ttl', k));
    expect(ttl).toBeLessThanOrEqual(180);
  }
});
