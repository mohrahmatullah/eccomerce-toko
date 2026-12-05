import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, seedOrder, sql } from '../../support/api';
import { waitFor } from '../../fixtures/notifications';
import { complete, presign, presignRaw, signedUrl, upload, uploadValid } from '../../support/media';
import { contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp } from '../../fixtures/media';
void [expectError, registerBuyer, registerSeller, seedOrder, sql, waitFor, complete, presign, presignRaw, signedUrl, upload, uploadValid, contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp];
const MB = 1024 * 1024;
const row = (id: string, col: string) => sql(`SELECT ${col} FROM media_files WHERE id='${id}'`);
const issues = async (res: { json(): Promise<any> }) => (await res.json()).error.details.map((d: any) => d.issue);

// media-upload-pipeline-M05
test('M05 object_key acak dan tanpa nama berkas', async ({ request }) => {
  const b = await registerBuyer(request);
  const f = jpeg();
  const k1 = row((await presign(request, 'buyer', b, 'DISPUTE_PHOTO', 'image/jpeg', f)).media_id, 'object_key');
  const k2 = row((await presign(request, 'buyer', b, 'DISPUTE_PHOTO', 'image/jpeg', f)).media_id, 'object_key');
  expect(k1).not.toBe(k2);
  for (const k of [k1, k2]) expect(k).toMatch(/^private\/[0-9a-f-]{36}-[0-9a-f]{32}$/);
});
