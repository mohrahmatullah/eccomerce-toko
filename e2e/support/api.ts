import { APIRequestContext, expect } from '@playwright/test';
import { execFileSync } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import path from 'node:path';

export const API = '/api/v1';
export const ROOT = path.resolve(__dirname, '..', '..');
const API_BIN = path.join(ROOT, 'backend', 'target', 'debug', 'api');

/** IP acak per tes: server memakai X-Forwarded-For (TRUST_PROXY) sehingga limit per-IP tidak saling mengganggu. */
export function uniqueIp(): string {
  const b = () => Math.floor(Math.random() * 250) + 1;
  return `10.${b()}.${b()}.${b()}`;
}

export interface ClientOpts {
  app?: 'com.daridanke.buyer' | 'com.daridanke.seller' | 'web-seller' | 'web-admin';
  version?: string;
  ip?: string;
  extra?: Record<string, string>;
}

/** Header klien standar FRD §6.1. */
export function clientHeaders(o: ClientOpts = {}): Record<string, string> {
  return {
    'X-App-Id': o.app ?? 'com.daridanke.buyer',
    'X-App-Version': o.version ?? '1.0.0',
    'X-Device-Id': randomUUID(),
    'X-Forwarded-For': o.ip ?? uniqueIp(),
    ...(o.extra ?? {}),
  };
}

export interface ErrorEnvelope {
  error: { code: string; message: string; details?: Array<{ field: string; issue: string }> };
  meta: { request_id: string };
}
export interface OkEnvelope<T = unknown> {
  data: T;
  meta: { request_id: string; next_cursor: string | null };
}

export const UUID_RE = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

/** Kontrak galat: envelope, kode stabil, pesan id-ID, request_id sama dengan header. */
export async function expectError(
  res: Awaited<ReturnType<APIRequestContext['get']>>,
  status: number,
  code: string,
  message?: string,
): Promise<ErrorEnvelope> {
  expect(res.status(), await res.text()).toBe(status);
  const body = (await res.json()) as ErrorEnvelope;
  expect(body.error.code).toBe(code);
  if (message) expect(body.error.message).toBe(message);
  expect(body.meta.request_id).toMatch(UUID_RE);
  expect(res.headers()['x-request-id']).toBe(body.meta.request_id);
  return body;
}

function env(): NodeJS.ProcessEnv {
  const pgAdmin = process.env.E2E_PG_ADMIN_URL ?? 'postgres://daridanke:daridanke@localhost:5433/postgres';
  const db = process.env.E2E_DB_NAME ?? 'daridanke_e2e';
  return {
    ...process.env,
    DATABASE_URL: `${pgAdmin.slice(0, pgAdmin.lastIndexOf('/'))}/${db}`,
    REDIS_URL: process.env.E2E_REDIS_URL ?? 'redis://localhost:6379/5',
    PASSWORD_PEPPER: process.env.PASSWORD_PEPPER ?? 'pepper-e2e-bukan-rahasia',
    ADMIN_PASSWORD: 'kata-sandi-e2e-1',
  };
}

export const E2E_ADMIN_EMAIL = 'e2e-admin@example.test';

/** Menjalankan CLI operator (`api <args>`); mengembalikan stdout, melempar bila gagal. */
export function cli(args: string[]): string {
  return execFileSync(API_BIN, args, { env: env(), encoding: 'utf8' });
}

/** Membuat admin e2e bila belum ada (idempoten). */
export function ensureAdmin(): void {
  try {
    cli(['admin:create', '--email', E2E_ADMIN_EMAIL]);
  } catch (e) {
    const msg = String((e as { stderr?: string }).stderr ?? e);
    if (!msg.includes('ALREADY_EXISTS')) throw e;
  }
}

/** Mengubah setting global lewat CLI operator `settings:set` (DB + invalidasi cache + publish). */
export function setSetting(key: string, value: unknown): void {
  ensureAdmin();
  cli(['settings:set', '--key', key, '--value', JSON.stringify(value), '--by', E2E_ADMIN_EMAIL]);
}

/** Jumlah efek uji (baris jobs TEST_EFFECT) dengan label tertentu. */
export async function effectCount(request: APIRequestContext, label: string): Promise<number> {
  const r = await request.get(`${API}/_test/effects?label=${label}`, { headers: clientHeaders() });
  return (await r.json()).data.count as number;
}
