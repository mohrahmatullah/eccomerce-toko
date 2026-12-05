import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, seedOrder, sql } from '../../support/api';
import { waitFor } from '../../fixtures/notifications';
import { complete, presign, presignRaw, signedUrl, upload, uploadValid } from '../../support/media';
import { contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp } from '../../fixtures/media';
void [expectError, registerBuyer, registerSeller, seedOrder, sql, waitFor, complete, presign, presignRaw, signedUrl, upload, uploadValid, contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp];
const MB = 1024 * 1024;
const row = (id: string, col: string) => sql(`SELECT ${col} FROM media_files WHERE id='${id}'`);
const issues = async (res: { json(): Promise<any> }) => (await res.json()).error.details.map((d: any) => d.issue);

// media-upload-pipeline-E02
test('E02 complete sebelum unggah -> OBJECT_MISSING', async ({ request }) => {
  const b = await registerBuyer(request);
  const p = await presign(request, 'buyer', b, 'DISPUTE_PHOTO', 'image/jpeg', jpeg());
  const c = await complete(request, 'buyer', b, p.media_id);
  expect(c.status()).toBe(400);
  expect(await issues(c)).toContain('OBJECT_MISSING');
  expect(row(p.media_id, 'verified_at')).toBe('');
});
