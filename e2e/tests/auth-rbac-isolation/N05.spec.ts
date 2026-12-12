import { test, expect } from '@playwright/test';
import { API, TEST_PASSWORD, expectError, registerBuyer, sql } from '../../support/api';

// auth-rbac-isolation-N05: akun SUSPENDED -> 403 ACCOUNT_SUSPENDED dengan alasan dan tanggal.
test('N05 akun disuspend ditolak login', async ({ request }) => {
  const b = await registerBuyer(request);
  sql(`UPDATE users SET status='SUSPENDED', status_reason='Terlalu banyak pembatalan', status_until=now()+interval '3 days' WHERE id='${b.user.id}'`);
  const res = await request.post(`${API}/auth/buyer/login`, { headers: b.headers, data: { phone: b.phone, password: TEST_PASSWORD } });
  const body = await expectError(res, 403, 'ACCOUNT_SUSPENDED');
  expect(body.error.message).toMatch(/^Akun Anda ditangguhkan sampai .+ Alasan: Terlalu banyak pembatalan\.$/);
  const d = Object.fromEntries((body.error.details ?? []).map((x) => [x.field, x.issue]));
  expect(d.status_reason).toBe('Terlalu banyak pembatalan');
  expect(new Date(d.status_until).getTime()).toBeGreaterThan(Date.now());
  expect(((await res.json()) as { data?: unknown }).data).toBeUndefined();
});

test('N05 password salah pada akun suspend tidak membocorkan status', async ({ request }) => {
  const b = await registerBuyer(request);
  sql(`UPDATE users SET status='SUSPENDED', status_reason='x', status_until=now()+interval '1 day' WHERE id='${b.user.id}'`);
  const res = await request.post(`${API}/auth/buyer/login`, { headers: b.headers, data: { phone: b.phone, password: 'Salah-Besar-1!' } });
  await expectError(res, 401, 'UNAUTHENTICATED');
});
