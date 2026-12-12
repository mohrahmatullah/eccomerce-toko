import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, setSetting, sql } from '../../support/api';
import { CHECK, GUARDED, JAKARTA, STUB, SURABAYA, check, composeRedis, events, expectIntegrity, expectMock, fix, post, redisCli } from '../../support/gps';
void [expectError, registerSeller, setSetting, sql, CHECK, GUARDED, JAKARTA, STUB, SURABAYA, check, composeRedis, events, expectIntegrity, expectMock, fix, post, redisCli, expect];
const actor = (r: Awaited<ReturnType<typeof registerBuyer>>) => ({ ...r, auth: { ...r.headers, Authorization: `Bearer ${r.access_token}` } });
const newBuyer = async (request: Parameters<typeof registerBuyer>[0]) => actor(await registerBuyer(request));
const newSeller = async (request: Parameters<typeof registerSeller>[0]) => actor(await registerSeller(request));

// gps-integrity-N10
test('N10 tanpa X-Integrity-Token -> INTEGRITY_FAILED tanpa efek', async ({ request }) => {
  const b = await newBuyer(request);
  await expectIntegrity(await check(request, b, fix(), null));
  expect(events(b.user.id)).toBe(0);
});
