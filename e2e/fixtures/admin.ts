import { request as pwRequest, test as base, type APIRequestContext, type Browser } from '@playwright/test';
import fs from 'node:fs';
import { makeAdmin, registerBuyer, seedOrder, sql, uniqueIp, type AdminAccount, type Registered } from '../support/api';
import { adminStorageState } from '../support/auth';

export { makeAdmin, totp } from '../support/api';
export type Role = 'SUPER_ADMIN' | 'OPS_ADMIN' | 'DISPUTE_MEDIATOR' | 'SUPPORT_VIEWER';

/** Fixture `api`: konteks tanpa cookie bersama, supaya sesi admin tidak bocor ke aktor lain. */
export const test = base.extend<{ api: APIRequestContext }>({
  api: async ({}, use) => {
    const ctx = await pwRequest.newContext({ baseURL: process.env.E2E_API_URL ?? 'http://127.0.0.1:8080' });
    await use(ctx);
    await ctx.dispose();
  },
});
test.beforeEach(({ context }) => context.setExtraHTTPHeaders({ 'X-Forwarded-For': uniqueIp() }));

/** Halaman web admin dengan sesi cookie nyata; `role` mengisi localStorage untuk menu. */
export async function adminPage(browser: Browser, baseURL: string, admin: AdminAccount, role: Role) {
  const state = JSON.parse(fs.readFileSync(adminStorageState(admin, new URL(baseURL).hostname), 'utf8'));
  state.origins = [{ origin: new URL(baseURL).origin, localStorage: [{ name: 'ddk_admin_role', value: role }] }];
  const ctx = await browser.newContext({ baseURL, storageState: state, extraHTTPHeaders: { 'X-Forwarded-For': uniqueIp() } });
  return { ctx, page: await ctx.newPage() };
}

/** Pembeli unik dengan nama unik (kata kunci pencarian). */
export async function seedBuyer(api: APIRequestContext, fullName: string): Promise<Registered> {
  const b = await registerBuyer(api);
  sql(`UPDATE users SET full_name='${fullName.replace(/'/g, "''")}' WHERE id='${b.user.id}'`);
  return b;
}

/** Jendela re-auth admin ditutup, sehingga aksi sensitif meminta password lagi. */
export const expireReauth = (admin: AdminAccount): string =>
  sql(`UPDATE users SET reauth_at = now() - interval '1 day' WHERE id='${admin.id}'`);

export { seedOrder, sql };
