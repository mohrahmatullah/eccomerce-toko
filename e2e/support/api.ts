import { APIRequestContext, expect } from '@playwright/test';
import { execFileSync } from 'node:child_process';
import { createHash, createHmac, randomBytes, randomInt, randomUUID } from 'node:crypto';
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

/** Kode OTP tetap untuk E2E (server dijalankan dengan OTP_TEST_CODE; hanya dev/test). */
export const OTP_TEST_CODE = '123456';
export const TEST_PASSWORD = 'Uji-Pass-2026!';

/** Nomor uji unik per skenario: `08` + 10 digit acak (bentuk lokal; server menormalkannya ke +62). */
export function uniqueLocalPhone(): string {
  return `08${randomInt(1_000_000_000, 9_999_999_999)}`;
}
export const toE164 = (local: string): string => `+62${local.slice(1)}`;

/** Menjalankan SQL ke database E2E (psql); mengembalikan hasil tanpa header/format. */
export function sql(query: string): string {
  return execFileSync('psql', [env().DATABASE_URL as string, '-tAqc', query], { encoding: 'utf8' }).trim();
}

/** Hash blacklist (HMAC-SHA256(pepper, `jenis|nilai`)); sama dengan `services::auth::blacklist_hash`. */
export function blacklistHash(kind: string, value: string): string {
  return createHmac('sha256', env().PASSWORD_PEPPER as string).update(`${kind}|${value}`).digest('hex');
}

/** Minta OTP register untuk nomor; mengembalikan header klien yang dipakai (device sama untuk register). */
export async function requestRegisterOtp(
  request: APIRequestContext,
  phone: string,
  headers = clientHeaders(),
) {
  const res = await request.post(`${API}/auth/buyer/otp/request`, { headers, data: { phone, purpose: 'REGISTER' } });
  return { res, headers };
}

export interface Registered {
  phone: string;
  headers: Record<string, string>;
  access_token: string;
  refresh_token: string;
  user: { id: string; role: string; phone_e164: string };
}

/** Mendaftarkan pembeli baru lewat API (OTP tetap) dan mengembalikan sesi + header perangkat yang dipakai. */
export async function registerBuyer(
  request: APIRequestContext,
  opts: { password?: string; headers?: Record<string, string> } = {},
): Promise<Registered> {
  const phone = uniqueLocalPhone();
  const { headers } = await requestRegisterOtp(request, phone, opts.headers);
  const res = await request.post(`${API}/auth/buyer/register`, {
    headers,
    data: { phone, otp_code: OTP_TEST_CODE, full_name: 'Pembeli Uji', password: opts.password ?? TEST_PASSWORD, accept_tos: true },
  });
  expect(res.status(), await res.text()).toBe(201);
  const { data } = await res.json();
  return { phone, headers, access_token: data.access_token, refresh_token: data.refresh_token, user: data.user };
}

export const sha256hex = (v: string): string => createHash('sha256').update(v).digest('hex');
export const bearer = (token: string): Record<string, string> => ({ Authorization: `Bearer ${token}` });

/** Login dari perangkat baru (alur OTP 202 -> 200) dan mengembalikan sesi serta header perangkat itu. */
export async function loginNewDevice(
  request: APIRequestContext,
  phone: string,
  password = TEST_PASSWORD,
  app: ClientOpts['app'] = 'com.daridanke.buyer',
  group: 'buyer' | 'seller' = 'buyer',
) {
  const headers = clientHeaders({ app });
  const first = await request.post(`${API}/auth/${group}/login`, { headers, data: { phone, password } });
  expect(first.status(), await first.text()).toBe(202);
  const res = await request.post(`${API}/auth/${group}/login`, { headers, data: { phone, password, otp_code: OTP_TEST_CODE } });
  expect(res.status(), await res.text()).toBe(200);
  const { data } = await res.json();
  return { headers, access_token: data.access_token as string, refresh_token: data.refresh_token as string };
}

/** Menyemai penjual+toko+order langsung ke DB (INSERT tidak memicu trigger transisi). Mengembalikan id order. */
export function seedOrder(buyerId: string, status = 'PENDING_SELLER'): { orderId: string; sellerId: string; storeId: string } {
  const sellerId = randomUUID();
  const storeId = randomUUID();
  const orderId = randomUUID();
  const n = randomInt(100000, 999999);
  sql(`INSERT INTO users (id, role, phone_e164, password_hash, full_name, status) VALUES ('${sellerId}', 'SELLER', '+62${randomInt(100000000, 999999999)}', 'x', 'Penjual Semai', 'ACTIVE')`);
  sql(`INSERT INTO stores (id, owner_id, name, slug, address_text, location, delivery_radius_m) VALUES ('${storeId}', '${sellerId}', 'Toko Semai', 'toko-${n}', 'Jl. Pasar 1', ST_SetSRID(ST_MakePoint(106.8, -6.2), 4326)::geography, 3000)`);
  sql(
    `INSERT INTO orders (id, order_code, short_code, buyer_id, store_id, status, subtotal_amount, delivery_fee, total_amount, recipient_name, recipient_phone, address_text, delivery_point, buyer_gps_point, store_point_snapshot, store_radius_snapshot_m, distance_m, idempotency_key) ` +
      `VALUES ('${orderId}', 'DDK-20261204-${n}', 's${n}', '${buyerId}', '${storeId}', '${status}', 100000, 10000, 110000, 'Budi', '+6281200000001', 'Jl. Mawar 5', ST_SetSRID(ST_MakePoint(106.81, -6.21), 4326)::geography, ST_SetSRID(ST_MakePoint(106.81, -6.21), 4326)::geography, ST_SetSRID(ST_MakePoint(106.8, -6.2), 4326)::geography, 3000, 1500, gen_random_uuid())`,
  );
  return { orderId, sellerId, storeId };
}

/** Mendaftarkan penjual baru (OTP tetap) lewat `/auth/seller/*` dengan app APK atau web. */
export async function registerSeller(
  request: APIRequestContext,
  app: 'com.daridanke.seller' | 'web-seller' = 'com.daridanke.seller',
): Promise<Registered> {
  const phone = uniqueLocalPhone();
  const headers = clientHeaders({ app });
  const otp = await request.post(`${API}/auth/seller/otp/request`, { headers, data: { phone, purpose: 'REGISTER' } });
  expect(otp.status(), await otp.text()).toBe(200);
  const res = await request.post(`${API}/auth/seller/register`, {
    headers,
    data: { phone, otp_code: OTP_TEST_CODE, full_name: 'Penjual Uji', password: TEST_PASSWORD, accept_tos: true },
  });
  expect(res.status(), await res.text()).toBe(201);
  const { data } = await res.json();
  return { phone, headers, access_token: data.access_token, refresh_token: data.refresh_token, user: data.user };
}

/** Payload JWT (tanpa verifikasi; hanya untuk memeriksa klaim di tes). */
export function jwtClaims(token: string): Record<string, string | number> {
  return JSON.parse(Buffer.from(token.split('.')[1], 'base64url').toString('utf8'));
}

// ---------------------------------------------------------------- admin (cookie + TOTP + CSRF)
export const ADMIN_PASSWORD = 'kata-sandi-e2e-1';
const B32 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';

function base32Decode(s: string): Buffer {
  let bits = 0;
  let value = 0;
  const out: number[] = [];
  for (const c of s.replace(/=+$/, '')) {
    value = (value << 5) | B32.indexOf(c);
    bits += 5;
    if (bits >= 8) {
      out.push((value >>> (bits - 8)) & 255);
      bits -= 8;
    }
  }
  return Buffer.from(out);
}

/** Kode TOTP RFC 6238 (SHA-1, 6 digit, 30 dtk) untuk `offsetSteps` langkah dari sekarang. */
export function totp(secretB32: string, offsetSteps = 0): string {
  const counter = Math.floor(Date.now() / 1000 / 30) + offsetSteps;
  const buf = Buffer.alloc(8);
  buf.writeBigUInt64BE(BigInt(counter));
  const h = createHmac('sha1', base32Decode(secretB32)).update(buf).digest();
  const off = h[h.length - 1] & 0x0f;
  const bin = ((h[off] & 0x7f) << 24) | (h[off + 1] << 16) | (h[off + 2] << 8) | h[off + 3];
  return String(bin % 1_000_000).padStart(6, '0');
}

export const adminHeaders = (extra: Record<string, string> = {}): Record<string, string> => ({
  ...clientHeaders({ app: 'web-admin' }),
  ...extra,
});

export interface AdminAccount {
  id: string;
  email: string;
  password: string;
  secret: string;
  recoveryCodes: string[];
  /** Header siap pakai: cookie sesi + CSRF + X-App-Id web-admin. */
  session: Record<string, string>;
  csrf: string;
}

export function cookiesFrom(res: { headersArray(): Array<{ name: string; value: string }> }): Record<string, string> {
  const out: Record<string, string> = {};
  for (const h of res.headersArray()) {
    if (h.name.toLowerCase() !== 'set-cookie') continue;
    const [kv] = h.value.split(';');
    const i = kv.indexOf('=');
    out[kv.slice(0, i)] = kv.slice(i + 1);
  }
  return out;
}

/** Membuat admin unik lewat CLI, mendaftarkan TOTP pada login pertama, dan mengembalikan sesi aktif. */
export async function makeAdmin(
  request: APIRequestContext,
  role: 'SUPER_ADMIN' | 'OPS_ADMIN' | 'DISPUTE_MEDIATOR' | 'SUPPORT_VIEWER' = 'SUPER_ADMIN',
): Promise<AdminAccount> {
  const email = `admin-${randomBytes(6).toString('hex')}@example.test`;
  cli(['admin:create', '--email', email]);
  if (role !== 'SUPER_ADMIN') sql(`UPDATE users SET admin_role='${role}' WHERE email='${email}'`);
  const id = sql(`SELECT id FROM users WHERE email='${email}'`);
  const headers = adminHeaders();
  const login = await request.post(`${API}/auth/admin/login`, { headers, data: { email, password: ADMIN_PASSWORD } });
  expect(login.status(), await login.text()).toBe(200);
  const l = (await login.json()).data;
  expect(l.totp_enrollment_required).toBe(true);
  const verify = await request.post(`${API}/auth/admin/mfa/verify`, {
    headers,
    data: { mfa_token: l.mfa_token, code: totp(l.totp_secret) },
  });
  expect(verify.status(), await verify.text()).toBe(200);
  const body = (await verify.json()).data;
  const c = cookiesFrom(verify);
  return {
    id,
    email,
    password: ADMIN_PASSWORD,
    secret: l.totp_secret,
    recoveryCodes: body.recovery_codes,
    csrf: body.csrf_token,
    session: { ...headers, Cookie: `ddk_admin=${c.ddk_admin}; ddk_csrf=${c.ddk_csrf}`, 'X-CSRF-Token': body.csrf_token },
  };
}
