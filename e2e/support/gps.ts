import { execFileSync } from 'node:child_process';
import { expect, type APIRequestContext } from '@playwright/test';
import { API, ROOT, expectError, sql } from './api';

/** Fix uji (design.md Gate 0): Jakarta valid, Surabaya untuk lompat kecepatan. */
export const JAKARTA = { lat: -6.2001, lng: 106.8166 };
export const SURABAYA = { lat: -7.2575, lng: 112.7521 };

export interface Fix {
  lat: number;
  lng: number;
  accuracy_m: number;
  captured_at: string;
  is_mock: boolean;
  provider: string;
}

/** Fix `ageSecs` detik lalu (negatif = masa depan). */
export function fix(over: Partial<Fix> & { ageSecs?: number } = {}): Fix {
  const { ageSecs = 5, ...rest } = over;
  return {
    ...JAKARTA,
    accuracy_m: 8.5,
    is_mock: false,
    provider: 'fused',
    captured_at: new Date(Date.now() - ageSecs * 1000).toISOString(),
    ...rest,
  };
}

/** Token integritas uji mode STUB (konvensi design.md). */
export const STUB = {
  ok: 'STUB-OK',
  replay: 'STUB-REPLAY',
  failVerdict: 'STUB-FAIL-VERDICT',
  wrongPkg: 'STUB-WRONG-PKG',
  badCert: 'STUB-BAD-CERT',
  badNonce: 'STUB-BAD-NONCE',
} as const;

export const CHECK = `${API}/buyer/location/check`;
export const GUARDED = `${API}/_test/gps-guarded`;

type Auth = { auth: Record<string, string> };

export function post(
  request: APIRequestContext,
  url: string,
  who: Auth,
  data: unknown,
  token: string | null = STUB.ok,
) {
  return request.post(url, { headers: { ...who.auth, ...(token ? { 'X-Integrity-Token': token } : {}) }, data });
}

export const check = (request: APIRequestContext, who: Auth, data: unknown, token: string | null = STUB.ok) =>
  post(request, CHECK, who, data, token);

export async function expectMock(res: Parameters<typeof expectError>[0], issue: string): Promise<void> {
  const body = await expectError(res, 403, 'MOCK_LOCATION_DETECTED', 'Matikan aplikasi lokasi palsu.');
  expect(body.error.details?.map((d: { issue: string }) => d.issue)).toContain(issue);
}

export const expectIntegrity = (res: Parameters<typeof expectError>[0]) =>
  expectError(res, 403, 'INTEGRITY_FAILED', 'Verifikasi perangkat gagal.');

/** Jumlah baris `gps_integrity_events` pengguna (opsional per jenis). */
export function events(userId: string, event?: string): number {
  const f = event ? ` AND event='${event}'` : '';
  return Number(sql(`SELECT count(*) FROM gps_integrity_events WHERE user_id='${userId}'${f}`));
}

const COMPOSE = ['compose', '-f', 'infra/docker-compose.yml'];
export function redisCli(...args: string[]): string {
  const db = (process.env.E2E_REDIS_URL ?? 'redis://localhost:6379/5').split('/').pop();
  return execFileSync('docker', [...COMPOSE, 'exec', '-T', 'redis', 'redis-cli', '-n', String(db), ...args], {
    cwd: ROOT,
    encoding: 'utf8',
  }).trim();
}

export function composeRedis(action: 'stop' | 'start'): void {
  execFileSync('docker', [...COMPOSE, action, 'redis'], { cwd: ROOT, stdio: 'ignore' });
  if (action === 'start') waitRedisLoaded();
}

/** Setelah start, Redis menjawab `LOADING` (BusyLoading) sementara `/readyz` sudah 200; tes berikutnya ikut gagal. Tunggu PONG. */
function waitRedisLoaded(timeoutMs = 30_000): void {
  const end = Date.now() + timeoutMs;
  while (Date.now() < end) {
    try {
      const out = execFileSync('docker', [...COMPOSE, 'exec', '-T', 'redis', 'redis-cli', 'ping'], { cwd: ROOT, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] });
      if (out.trim() === 'PONG') return;
    } catch {
      // belum siap: coba lagi
    }
    Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 200);
  }
  throw new Error('Redis belum selesai memuat data');
}
