import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, setSetting, sql } from '../../support/api';
import { CHECK, GUARDED, JAKARTA, STUB, SURABAYA, check, composeRedis, events, expectIntegrity, expectMock, fix, post, redisCli } from '../../support/gps';
void [expectError, registerSeller, setSetting, sql, CHECK, GUARDED, JAKARTA, STUB, SURABAYA, check, composeRedis, events, expectIntegrity, expectMock, fix, post, redisCli, expect];
const actor = (r: Awaited<ReturnType<typeof registerBuyer>>) => ({ ...r, auth: { ...r.headers, Authorization: `Bearer ${r.access_token}` } });
const newBuyer = async (request: Parameters<typeof registerBuyer>[0]) => actor(await registerBuyer(request));
const newSeller = async (request: Parameters<typeof registerSeller>[0]) => actor(await registerSeller(request));

// gps-integrity-N06
test('N06 fix berumur 121 detik -> STALE_FIX tanpa event', async ({ request }) => {
  const b = await newBuyer(request);
  const body = await expectError(await check(request, b, fix({ ageSecs: 121 })), 400, 'VALIDATION_ERROR', 'Data lokasi tidak valid.');
  expect(body.error.details?.map((d: { issue: string }) => d.issue)).toContain('STALE_FIX');
  expect(events(b.user.id)).toBe(0);
});
