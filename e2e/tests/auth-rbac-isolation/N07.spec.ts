import { test, expect } from '@playwright/test';
import { API, expectError, registerBuyer, sql } from '../../support/api';

// auth-rbac-isolation-N07: refresh dipakai ulang -> TOKEN_REUSE_DETECTED, seluruh family dicabut.
test('N07 pemakaian ulang refresh token mencabut family', async ({ request }) => {
  const b = await registerBuyer(request);
  const refresh = (t: string) => request.post(`${API}/auth/buyer/refresh`, { headers: b.headers, data: { refresh_token: t } });
  const first = await refresh(b.refresh_token);
  const next = (await first.json()).data.refresh_token as string;

  const reuse = await refresh(b.refresh_token);
  await expectError(reuse, 401, 'TOKEN_REUSE_DETECTED', 'Sesi tidak valid. Silakan masuk kembali.');
  expect(sql(`SELECT count(*) FROM refresh_tokens WHERE user_id='${b.user.id}' AND revoked_at IS NULL`)).toBe('0');

  const afterRevoke = await refresh(next);
  await expectError(afterRevoke, 401, 'UNAUTHENTICATED');
});
