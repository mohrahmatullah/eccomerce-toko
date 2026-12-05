import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, setSetting, sql } from '../../support/api';
import { CHECK, GUARDED, JAKARTA, STUB, SURABAYA, check, composeRedis, events, expectIntegrity, expectMock, fix, post, redisCli } from '../../support/gps';
void [expectError, registerSeller, setSetting, sql, CHECK, GUARDED, JAKARTA, STUB, SURABAYA, check, composeRedis, events, expectIntegrity, expectMock, fix, post, redisCli, expect];
const actor = (r: Awaited<ReturnType<typeof registerBuyer>>) => ({ ...r, auth: { ...r.headers, Authorization: `Bearer ${r.access_token}` } });
const newBuyer = async (request: Parameters<typeof registerBuyer>[0]) => actor(await registerBuyer(request));
const newSeller = async (request: Parameters<typeof registerSeller>[0]) => actor(await registerSeller(request));

// gps-integrity-M02
test('M02 is_mock=false + lompat -> IMPOSSIBLE_SPEED', async ({ request }) => {
  const b = await newBuyer(request);
  expect((await check(request, b, fix({ ...JAKARTA, ageSecs: 60, is_mock: false }))).status()).toBe(200);
  await expectMock(await check(request, b, fix({ ...SURABAYA, ageSecs: 0, is_mock: false })), 'IMPOSSIBLE_SPEED');
});
