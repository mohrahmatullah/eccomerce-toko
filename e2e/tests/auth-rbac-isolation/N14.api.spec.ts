import { test, expect } from '@playwright/test';
import { API, TEST_PASSWORD, adminHeaders, clientHeaders, expectError, registerBuyer, uniqueLocalPhone } from '../../support/api';

// auth-rbac-isolation-N14 (VULN-004): nomor/email tak terdaftar dikunci persis seperti akun nyata,
// sehingga ACCOUNT_LOCKED bukan oracle keberadaan akun.
test('N14 nomor tak terdaftar: 5 gagal -> 423 ACCOUNT_LOCKED seperti akun nyata', async ({ request }) => {
  const phone = uniqueLocalPhone();
  const headers = clientHeaders();
  const login = (password: string) => request.post(`${API}/auth/buyer/login`, { headers, data: { phone, password } });
  for (let i = 0; i < 5; i++) await expectError(await login('Salah-Besar-1!'), 401, 'UNAUTHENTICATED');
  const locked = await login(TEST_PASSWORD);
  await expectError(locked, 423, 'ACCOUNT_LOCKED', 'Akun dikunci sementara. Coba lagi 15 menit.');
  const secs = Number(locked.headers()['retry-after']);
  expect(secs).toBeGreaterThan(800);
  expect(secs).toBeLessThanOrEqual(900);
});

test('N14 respons kunci akun nyata dan tak terdaftar berbentuk sama', async ({ request }) => {
  const real = await registerBuyer(request);
  const shape = async (phone: string, h: Record<string, string>) => {
    for (let i = 0; i < 5; i++) await request.post(`${API}/auth/buyer/login`, { headers: h, data: { phone, password: 'Salah-Besar-1!' } });
    const res = await request.post(`${API}/auth/buyer/login`, { headers: h, data: { phone, password: 'Salah-Besar-1!' } });
    const body = await res.json();
    return { status: res.status(), code: body.error.code, message: body.error.message, retry: Number(res.headers()['retry-after']) };
  };
  const a = await shape(real.phone, real.headers);
  const b = await shape(uniqueLocalPhone(), clientHeaders());
  expect({ ...b, retry: 0 }).toEqual({ ...a, retry: 0 });
  expect(Math.abs(a.retry - b.retry)).toBeLessThanOrEqual(5);
});

test('N14 email admin tak terdaftar: 5 gagal -> 423 ACCOUNT_LOCKED', async ({ request }) => {
  const email = `tidak-ada-${Date.now()}@example.test`;
  const headers = adminHeaders();
  const login = () => request.post(`${API}/auth/admin/login`, { headers, data: { email, password: 'Salah-Besar-1!' } });
  for (let i = 0; i < 5; i++) await expectError(await login(), 401, 'UNAUTHENTICATED');
  await expectError(await login(), 423, 'ACCOUNT_LOCKED');
});
