import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, seedOrder, sql } from '../../support/api';
import { waitFor } from '../../fixtures/notifications';
import { complete, presign, presignRaw, signedUrl, upload, uploadValid } from '../../support/media';
import { contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp } from '../../fixtures/media';
void [expectError, registerBuyer, registerSeller, seedOrder, sql, waitFor, complete, presign, presignRaw, signedUrl, upload, uploadValid, contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp];
const MB = 1024 * 1024;
const row = (id: string, col: string) => sql(`SELECT ${col} FROM media_files WHERE id='${id}'`);
const issues = async (res: { json(): Promise<any> }) => (await res.json()).error.details.map((d: any) => d.issue);

// media-upload-pipeline-E06
test('E06 URL kedaluwarsa setelah 61 detik ditolak storage', async ({ request }) => {
  test.setTimeout(120_000);
  const s = await registerSeller(request);
  const id = await uploadValid(request, 'seller', s, 'SELFIE', 'image/jpeg', jpeg());
  const { url, expires_in } = (await (await signedUrl(request, 'seller', s, id)).json()).data;
  expect(expires_in).toBeLessThanOrEqual(60);
  expect((await request.get(url)).status()).toBe(200);
  await new Promise((r) => setTimeout(r, 61_000));
  expect((await request.get(url)).status()).toBe(403);
});
