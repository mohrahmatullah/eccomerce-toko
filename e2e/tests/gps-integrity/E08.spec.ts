import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, setSetting, sql } from '../../support/api';
import { CHECK, GUARDED, JAKARTA, STUB, SURABAYA, check, composeRedis, events, expectIntegrity, expectMock, fix, post, redisCli } from '../../support/gps';
void [expectError, registerSeller, setSetting, sql, CHECK, GUARDED, JAKARTA, STUB, SURABAYA, check, composeRedis, events, expectIntegrity, expectMock, fix, post, redisCli, expect];
const actor = (r: Awaited<ReturnType<typeof registerBuyer>>) => ({ ...r, auth: { ...r.headers, Authorization: `Bearer ${r.access_token}` } });
const newBuyer = async (request: Parameters<typeof registerBuyer>[0]) => actor(await registerBuyer(request));
const newSeller = async (request: Parameters<typeof registerSeller>[0]) => actor(await registerSeller(request));

// gps-integrity-E08
test('E08 Redis mati: nonce fail-closed INTEGRITY_FAILED', async ({ request }) => {
  const b = await newBuyer(request);
  composeRedis('stop');
  try {
    await expectIntegrity(await check(request, b, fix()));
  } finally {
    composeRedis('start');
    await expect.poll(async () => (await request.get('/readyz')).status(), { timeout: 30_000 }).toBe(200);
  }
});
