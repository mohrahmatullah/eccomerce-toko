import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, seedOrder, sql } from '../../support/api';
import { waitFor } from '../../fixtures/notifications';
import { complete, presign, presignRaw, signedUrl, upload, uploadValid } from '../../support/media';
import { contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp } from '../../fixtures/media';
void [expectError, registerBuyer, registerSeller, seedOrder, sql, waitFor, complete, presign, presignRaw, signedUrl, upload, uploadValid, contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp];
const MB = 1024 * 1024;
const row = (id: string, col: string) => sql(`SELECT ${col} FROM media_files WHERE id='${id}'`);
const issues = async (res: { json(): Promise<any> }) => (await res.json()).error.details.map((d: any) => d.issue);

// media-upload-pipeline-C01
test('C01 pembeli menyiapkan dan menyelesaikan foto bukti komplain', async ({ request }) => {
  const b = await registerBuyer(request);
  const file = jpeg({ padTo: 2 * MB });
  const p = await presign(request, 'buyer', b, 'DISPUTE_PHOTO', 'image/jpeg', file);
  expect(p.expires_in).toBe(300);
  expect(p.upload_url).toContain('/daridanke-media');
  expect(row(p.media_id, 'object_key')).toMatch(/^private\//);
  expect(row(p.media_id, 'verified_at')).toBe('');
  expect((await upload(request, p, file, 'image/jpeg')).status()).toBeLessThan(300);
  const c = await complete(request, 'buyer', b, p.media_id);
  expect(c.status()).toBe(200);
  expect((await c.json()).data.verified).toBe(true);
  expect(row(p.media_id, 'verified_at')).not.toBe('');
});
