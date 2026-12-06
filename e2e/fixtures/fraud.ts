// fraud-reputation 6.1: strike mundur waktu, hash blacklist, nomor/fingerprint unik, panggilan admin.
import { type APIRequestContext } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { API, blacklistHash, makeAdmin, sha256hex, sql, type AdminAccount } from '../support/api';

/** Menambah `n` strike aktif langsung ke DB (tanpa efek otomatis), dibuat `ageDays` hari lalu. */
export function seedStrikes(userId: string, target: 'BUYER' | 'SELLER', n: number, ageDays = 0, code = 'BUYER_LATE_CANCEL'): void {
  for (let i = 0; i < n; i++) {
    sql(
      `INSERT INTO strikes (id, target, user_id, code, points, expires_at, created_by, created_at) ` +
        `VALUES (gen_random_uuid(), '${target}', '${userId}', '${code}', 1, now() - interval '${ageDays} days' + interval '90 days', 'SYSTEM', now() - interval '${ageDays} days')`,
    );
  }
}

export const activeStrikes = (userId: string): number =>
  Number(sql(`SELECT count(*) FROM strikes WHERE user_id='${userId}' AND cancelled_at IS NULL AND expires_at > now()`));

export const uniqueFingerprint = (): string => `fp-${randomUUID()}`;
export const deviceHash = (rawDeviceId: string): string => sha256hex(rawDeviceId);

export function blacklist(kind: 'PHONE' | 'DEVICE' | 'IP', value: string): void {
  sql(
    `INSERT INTO blacklists (id, kind, value_hash, reason) VALUES (gen_random_uuid(), '${kind}', '\\x${blacklistHash(kind, value)}', 'uji')`,
  );
}

export const adminOf = (request: APIRequestContext, role: Parameters<typeof makeAdmin>[1]): Promise<AdminAccount> => makeAdmin(request, role);

export const adminPost = (request: APIRequestContext, a: AdminAccount, path: string, data: unknown) =>
  request.post(`${API}/admin${path}`, { headers: a.session, data });

export const tier = (userId: string): string => sql(`SELECT trust FROM buyer_profiles WHERE user_id='${userId}'`);
export const codBlockedUntil = (userId: string): string => sql(`SELECT cod_blocked_until FROM buyer_profiles WHERE user_id='${userId}'`);
export const userStatus = (userId: string): string => sql(`SELECT status FROM users WHERE id='${userId}'`);

/** Menjadwalkan `STRIKE_DECAY` sekarang (dedupe unik per panggilan agar tidak bentrok dengan jadwal harian). */
export const runDecay = (): void =>
  void sql(
    `INSERT INTO jobs (id, job_type, run_at, payload, dedupe_key) VALUES (gen_random_uuid(), 'STRIKE_DECAY', now() - interval '1 second', '{}', 'STRIKE_DECAY:uji-${randomUUID()}')`,
  );
