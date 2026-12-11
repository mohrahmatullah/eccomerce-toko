import { createPrivateKey, randomUUID, sign } from 'node:crypto';

// Kunci penandatangan E2E (start-api.sh: JWT_SIGNING_KEYS / JWT_CURRENT_KID); seed uji publik, bukan rahasia.
const SPEC = process.env.JWT_SIGNING_KEYS ?? 'e2e-1:CQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQk=';
const [KID, SEED_B64] = (process.env.JWT_CURRENT_KID ? [process.env.JWT_CURRENT_KID, SPEC.split(',').find((p) => p.startsWith(process.env.JWT_CURRENT_KID + ':'))!.split(':')[1]] : SPEC.split(',')[0].split(':')) as [string, string];
const PKCS8_ED25519_PREFIX = Buffer.from('302e020100300506032b657004220420', 'hex');

export interface JwtClaims {
  iss: string;
  sub: string;
  aud: string;
  role: string;
  app_pkg: string;
  did: string;
  jti: string;
  iat: number;
  exp: number;
}

/** Merakit JWT EdDSA dengan kunci E2E untuk skenario "klaim tidak konsisten" (token rakitan yang tanda tangannya sah). */
export function forgeJwt(base: Partial<JwtClaims> & Pick<JwtClaims, 'sub' | 'did'>, over: Partial<JwtClaims> = {}): string {
  const now = Math.floor(Date.now() / 1000);
  const claims: JwtClaims = { iss: 'daridanke', aud: 'daridanke-buyer', role: 'BUYER', app_pkg: 'com.daridanke.buyer', jti: randomUUID(), iat: now, exp: now + 600, ...base, ...over };
  const b64 = (o: object) => Buffer.from(JSON.stringify(o)).toString('base64url');
  const head = b64({ alg: 'EdDSA', typ: 'JWT', kid: KID });
  const body = b64(claims);
  const key = createPrivateKey({ key: Buffer.concat([PKCS8_ED25519_PREFIX, Buffer.from(SEED_B64, 'base64')]), format: 'der', type: 'pkcs8' });
  return `${head}.${body}.${sign(null, Buffer.from(`${head}.${body}`), key).toString('base64url')}`;
}
