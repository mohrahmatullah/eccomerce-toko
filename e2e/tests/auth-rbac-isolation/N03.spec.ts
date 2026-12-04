import { test, expect } from '@playwright/test';
import { API, TEST_PASSWORD, expectError, registerBuyer, sql } from '../../support/api';

// auth-rbac-isolation-N03: 5 password salah -> 423 ACCOUNT_LOCKED walau password benar.
test('N03 lockout setelah 5 gagal', async ({ request }) => {
  const b = await registerBuyer(request);
  const login = (password: string) =>
    request.post(`${API}/auth/buyer/login`, { headers: b.headers, data: { phone: b.phone, password } });
  for (let i = 0; i < 5; i++) {
    const r = await login('Salah-Besar-1!');
    await expectError(r, 401, 'UNAUTHENTICATED');
  }
  const locked = await login(TEST_PASSWORD);
  await expectError(locked, 423, 'ACCOUNT_LOCKED', 'Akun dikunci sementara. Coba lagi 15 menit.');
  expect(Number(locked.headers()['retry-after'])).toBeGreaterThan(800);
  expect(sql(`SELECT locked_until > now() FROM users WHERE id='${b.user.id}'`)).toBe('t');
});

test('N03 kunci kedua lebih lama (progresif x2) dan sukses mereset hitungan', async ({ request }) => {
  const b = await registerBuyer(request);
  const login = (password: string) =>
    request.post(`${API}/auth/buyer/login`, { headers: b.headers, data: { phone: b.phone, password } });
  for (let i = 0; i < 4; i++) await login('Salah-Besar-1!');
  expect((await login(TEST_PASSWORD)).status()).toBe(200); // 4 gagal belum mengunci; sukses mereset
  expect(sql(`SELECT failed_login_count FROM users WHERE id='${b.user.id}'`)).toBe('0');

  for (let i = 0; i < 5; i++) await login('Salah-Besar-1!');
  sql(`UPDATE users SET locked_until = now() - interval '1 second' WHERE id='${b.user.id}'`); // kunci pertama berakhir
  for (let i = 0; i < 5; i++) await login('Salah-Besar-1!');
  const secs = Number(sql(`SELECT extract(epoch FROM locked_until - now()) FROM users WHERE id='${b.user.id}'`));
  expect(secs).toBeGreaterThan(1700); // 30 menit
  expect(secs).toBeLessThanOrEqual(1800);
});
