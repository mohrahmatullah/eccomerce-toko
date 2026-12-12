import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, setSetting, sql } from '../../support/api';
import { CHECK, GUARDED, JAKARTA, STUB, SURABAYA, check, composeRedis, events, expectIntegrity, expectMock, fix, post, redisCli } from '../../support/gps';
void [expectError, registerSeller, setSetting, sql, CHECK, GUARDED, JAKARTA, STUB, SURABAYA, check, composeRedis, events, expectIntegrity, expectMock, fix, post, redisCli, expect];
const actor = (r: Awaited<ReturnType<typeof registerBuyer>>) => ({ ...r, auth: { ...r.headers, Authorization: `Bearer ${r.access_token}` } });
const newBuyer = async (request: Parameters<typeof registerBuyer>[0]) => actor(await registerBuyer(request));
const newSeller = async (request: Parameters<typeof registerSeller>[0]) => actor(await registerSeller(request));

// gps-integrity-C08
test('C08 kebijakan WARN: ok:true MOCK_WARN, event tetap tercatat', async ({ request }) => {
  const b = await newBuyer(request);
  setSetting('mock_gps_policy', 'WARN');
  try {
    const res = await check(request, b, fix({ is_mock: true }));
    expect(res.status()).toBe(200);
    expect((await res.json()).data).toEqual({ ok: true, reason: 'MOCK_WARN' });
    expect(events(b.user.id, 'MOCK_FLAG')).toBe(1);
  } finally {
    setSetting('mock_gps_policy', 'BLOCK');
  }
});
