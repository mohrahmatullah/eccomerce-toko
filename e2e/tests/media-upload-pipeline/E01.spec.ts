import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, seedOrder, sql } from '../../support/api';
import { waitFor } from '../../fixtures/notifications';
import { complete, presign, presignRaw, signedUrl, upload, uploadValid } from '../../support/media';
import { contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp } from '../../fixtures/media';
void [expectError, registerBuyer, registerSeller, seedOrder, sql, waitFor, complete, presign, presignRaw, signedUrl, upload, uploadValid, contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp];
const MB = 1024 * 1024;
const row = (id: string, col: string) => sql(`SELECT ${col} FROM media_files WHERE id='${id}'`);
const issues = async (res: { json(): Promise<any> }) => (await res.json()).error.details.map((d: any) => d.issue);

// media-upload-pipeline-E01
test('E01 complete dua kali: 200 identik, verified_at tetap', async ({ request }) => {
  const b = await registerBuyer(request);
  const f = jpeg();
  const p = await presign(request, 'buyer', b, 'DISPUTE_PHOTO', 'image/jpeg', f);
  await upload(request, p, f, 'image/jpeg');
  const c1 = await complete(request, 'buyer', b, p.media_id);
  const at = row(p.media_id, 'verified_at');
  const c2 = await complete(request, 'buyer', b, p.media_id);
  expect(c2.status()).toBe(200);
  expect((await c2.json()).data).toEqual((await c1.json()).data);
  expect(row(p.media_id, 'verified_at')).toBe(at);
});
