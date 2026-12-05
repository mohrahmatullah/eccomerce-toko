import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, seedOrder, sql } from '../../support/api';
import { waitFor } from '../../fixtures/notifications';
import { complete, presign, presignRaw, signedUrl, upload, uploadValid } from '../../support/media';
import { contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp } from '../../fixtures/media';
void [expectError, registerBuyer, registerSeller, seedOrder, sql, waitFor, complete, presign, presignRaw, signedUrl, upload, uploadValid, contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp];
const MB = 1024 * 1024;
const row = (id: string, col: string) => sql(`SELECT ${col} FROM media_files WHERE id='${id}'`);
const issues = async (res: { json(): Promise<any> }) => (await res.json()).error.details.map((d: any) => d.issue);

// media-upload-pipeline-M03
test('M03 sha256 tidak cocok -> HASH_MISMATCH', async ({ request }) => {
  const b = await registerBuyer(request);
  const f = jpeg({ padTo: 2048 });
  const p = await presign(request, 'buyer', b, 'DISPUTE_PHOTO', 'image/jpeg', f, { sha: sha256(Buffer.from('lain')) });
  await upload(request, p, f, 'image/jpeg');
  const c = await complete(request, 'buyer', b, p.media_id);
  expect(c.status()).toBe(400);
  expect(await issues(c)).toContain('HASH_MISMATCH');
});
