import { test, expect } from '@playwright/test';
import { API, registerBuyer, sql } from '../../support/api';

// auth-rbac-isolation-E05: dua refresh paralel dengan token sama -> 1 sukses, 1 reuse, family dicabut.
test('E05 refresh paralel', async ({ request }) => {
  const b = await registerBuyer(request);
  const call = () => request.post(`${API}/auth/buyer/refresh`, { headers: b.headers, data: { refresh_token: b.refresh_token } });
  const [x, y] = await Promise.all([call(), call()]);
  const statuses = [x.status(), y.status()].sort();
  expect(statuses).toEqual([200, 401]);
  const loser = x.status() === 401 ? x : y;
  expect((await loser.json()).error.code).toBe('TOKEN_REUSE_DETECTED');
  expect(sql(`SELECT count(*) FROM refresh_tokens WHERE user_id='${b.user.id}' AND revoked_at IS NULL`)).toBe('0');
});
