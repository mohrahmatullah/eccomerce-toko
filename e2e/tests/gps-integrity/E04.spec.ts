import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, setSetting, sql } from '../../support/api';
import { CHECK, GUARDED, JAKARTA, STUB, SURABAYA, check, composeRedis, events, expectIntegrity, expectMock, fix, post, redisCli } from '../../support/gps';
void [expectError, registerSeller, setSetting, sql, CHECK, GUARDED, JAKARTA, STUB, SURABAYA, check, composeRedis, events, expectIntegrity, expectMock, fix, post, redisCli, expect];
const actor = (r: Awaited<ReturnType<typeof registerBuyer>>) => ({ ...r, auth: { ...r.headers, Authorization: `Bearer ${r.access_token}` } });
const newBuyer = async (request: Parameters<typeof registerBuyer>[0]) => actor(await registerBuyer(request));
const newSeller = async (request: Parameters<typeof registerSeller>[0]) => actor(await registerSeller(request));

// gps-integrity-E04
test('E04 tiga MOCK_FLAG / 24 jam: insiden ke-3 ditandai flagged_for_review', async ({ request }) => {
  const b = await newBuyer(request);
  for (let i = 0; i < 3; i++) await expectMock(await check(request, b, fix({ is_mock: true })), 'MOCK_FLAG');
  expect(events(b.user.id, 'MOCK_FLAG')).toBe(3);
  const flagged = sql(`SELECT count(*) FROM gps_integrity_events WHERE user_id='${b.user.id}' AND detail->>'flagged_for_review'='true'`);
  expect(Number(flagged)).toBe(1);
});
