import { test as base, expect, type APIRequestContext } from '@playwright/test';
import fs from 'node:fs';
import path from 'node:path';
import { ROOT, bearer, makeAdmin, registerBuyer, registerSeller, type AdminAccount, type Registered } from './api';

/**
 * Fixture auth: pembeli, penjual, dan admin unik per skenario (dibuat lewat API/CLI, tanpa data bersama).
 * `OTP_TEST_CODE` hanya berlaku di dev/test (server menolak start di produksi bila terisi).
 */
export interface Actor extends Registered {
  /** Header siap pakai: header klien perangkat + Authorization Bearer. */
  auth: Record<string, string>;
}

const asActor = (r: Registered): Actor => ({ ...r, auth: { ...r.headers, ...bearer(r.access_token) } });

export const test = base.extend<{
  buyer: Actor;
  seller: Actor;
  admin: AdminAccount;
}>({
  buyer: async ({ request }, use) => use(asActor(await registerBuyer(request))),
  seller: async ({ request }, use) => use(asActor(await registerSeller(request))),
  admin: async ({ request }, use) => use(await makeAdmin(request)),
});

export { expect };

/**
 * Menulis `storageState` Playwright berisi cookie sesi admin (untuk tes web `/admin`).
 * Mengembalikan path berkas; hanya cookie ddk_admin dan ddk_csrf (bukan rahasia pengguna lain).
 */
export function adminStorageState(admin: AdminAccount, baseHost = '127.0.0.1'): string {
  const cookie = Object.fromEntries(admin.session.Cookie.split('; ').map((kv) => kv.split('=') as [string, string]));
  const dir = path.join(ROOT, 'test-results', 'auth-state');
  fs.mkdirSync(dir, { recursive: true });
  const file = path.join(dir, `admin-${admin.id}.json`);
  const base = { domain: baseHost, path: '/', expires: -1, secure: true, sameSite: 'Strict' as const };
  fs.writeFileSync(
    file,
    JSON.stringify({
      cookies: [
        { ...base, name: 'ddk_admin', value: cookie.ddk_admin, httpOnly: true },
        { ...base, name: 'ddk_csrf', value: cookie.ddk_csrf, httpOnly: false },
      ],
      origins: [],
    }),
  );
  return file;
}

/** Token pembeli/penjual untuk `localStorage` web: `{ access_token, refresh_token }`. */
export function tokenStorageState(a: Registered, origin: string, key = 'ddk_session'): string {
  const dir = path.join(ROOT, 'test-results', 'auth-state');
  fs.mkdirSync(dir, { recursive: true });
  const file = path.join(dir, `${a.user.role.toLowerCase()}-${a.user.id}.json`);
  fs.writeFileSync(
    file,
    JSON.stringify({
      cookies: [],
      origins: [{ origin, localStorage: [{ name: key, value: JSON.stringify({ access_token: a.access_token, refresh_token: a.refresh_token }) }] }],
    }),
  );
  return file;
}

/** Sesi aktif? (200 pada GET /me) Berguna sebagai pemeriksaan fixture. */
export async function isSignedIn(request: APIRequestContext, headers: Record<string, string>): Promise<boolean> {
  return (await request.get('/api/v1/me', { headers })).status() === 200;
}
