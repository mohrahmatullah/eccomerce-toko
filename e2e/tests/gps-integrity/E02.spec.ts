import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, setSetting, sql } from '../../support/api';
import { CHECK, GUARDED, JAKARTA, STUB, SURABAYA, check, composeRedis, events, expectIntegrity, expectMock, fix, post, redisCli } from '../../support/gps';
void [expectError, registerSeller, setSetting, sql, CHECK, GUARDED, JAKARTA, STUB, SURABAYA, check, composeRedis, events, expectIntegrity, expectMock, fix, post, redisCli, expect];
const actor = (r: Awaited<ReturnType<typeof registerBuyer>>) => ({ ...r, auth: { ...r.headers, Authorization: `Bearer ${r.access_token}` } });
const newBuyer = async (request: Parameters<typeof registerBuyer>[0]) => actor(await registerBuyer(request));
const newSeller = async (request: Parameters<typeof registerSeller>[0]) => actor(await registerSeller(request));

// gps-integrity-E02
test('E02 accuracy 150 -> ok:false ACCURACY_LOW tanpa event blokir', async ({ request }) => {
  const b = await newBuyer(request);
  const res = await check(request, b, fix({ accuracy_m: 150 }));
  expect(res.status()).toBe(200);
  expect((await res.json()).data).toEqual({ ok: false, reason: 'ACCURACY_LOW' });
  expect(events(b.user.id)).toBe(0);
});
