// media-upload-pipeline 3.1: presign -> POST ke storage -> complete.
import { expect, type APIRequestContext, type APIResponse } from '@playwright/test';
import { API, bearer, type Registered } from './api';
import { sha256 } from '../fixtures/media';

export interface PresignOut {
  media_id: string;
  upload_url: string;
  headers: Record<string, string>;
  expires_in: number;
}

export type Who = 'buyer' | 'seller';
const auth = (u: Registered) => ({ ...u.headers, ...bearer(u.access_token) });

export async function presignRaw(
  request: APIRequestContext,
  who: Who,
  u: Registered,
  body: { purpose: string; mime_type: string; size_bytes: number; sha256: string },
): Promise<APIResponse> {
  return request.post(`${API}/${who}/media/presign`, { headers: auth(u), data: body });
}

export async function presign(
  request: APIRequestContext,
  who: Who,
  u: Registered,
  purpose: string,
  mime: string,
  file: Buffer,
  declared?: { size?: number; sha?: string },
): Promise<PresignOut> {
  const res = await presignRaw(request, who, u, {
    purpose,
    mime_type: mime,
    size_bytes: declared?.size ?? file.length,
    sha256: declared?.sha ?? sha256(file),
  });
  expect(res.status(), await res.text()).toBe(200);
  return (await res.json()).data as PresignOut;
}

export async function upload(request: APIRequestContext, p: PresignOut, file: Buffer, mime: string): Promise<APIResponse> {
  return request.post(p.upload_url, { multipart: { ...p.headers, file: { name: 'file', mimeType: mime, buffer: file } } });
}

export async function complete(request: APIRequestContext, who: Who, u: Registered, id: string): Promise<APIResponse> {
  return request.post(`${API}/${who}/media/${id}/complete`, { headers: auth(u) });
}

export async function signedUrl(request: APIRequestContext, who: Who, u: Registered, id: string): Promise<APIResponse> {
  return request.get(`${API}/${who}/media/${id}/url`, { headers: auth(u) });
}

/** Presign + unggah + complete untuk berkas valid; mengembalikan media_id. */
export async function uploadValid(
  request: APIRequestContext, who: Who, u: Registered, purpose: string, mime: string, file: Buffer,
): Promise<string> {
  const p = await presign(request, who, u, purpose, mime, file);
  const up = await upload(request, p, file, mime);
  expect(up.status(), await up.text()).toBeLessThan(300);
  const c = await complete(request, who, u, p.media_id);
  expect(c.status(), await c.text()).toBe(200);
  return p.media_id;
}

export const authHeaders = auth;
