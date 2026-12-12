import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, seedOrder, sql } from '../../support/api';
import { waitFor } from '../../fixtures/notifications';
import { complete, presign, presignRaw, signedUrl, upload, uploadValid } from '../../support/media';
import { contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp } from '../../fixtures/media';
void [expectError, registerBuyer, registerSeller, seedOrder, sql, waitFor, complete, presign, presignRaw, signedUrl, upload, uploadValid, contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp];
const MB = 1024 * 1024;
const row = (id: string, col: string) => sql(`SELECT ${col} FROM media_files WHERE id='${id}'`);
const issues = async (res: { json(): Promise<any> }) => (await res.json()).error.details.map((d: any) => d.issue);

// media-upload-pipeline-C03
test('C03 pemilik membaca berkas privat lewat signed URL <= 60 detik', async ({ request }) => {
  const s = await registerSeller(request);
  const file = jpeg({ padTo: 4096 });
  const id = await uploadValid(request, 'seller', s, 'SELFIE', 'image/jpeg', file);
  const res = await signedUrl(request, 'seller', s, id);
  expect(res.status()).toBe(200);
  const { url, expires_in } = (await res.json()).data;
  expect(expires_in).toBeLessThanOrEqual(60);
  const dl = await request.get(url);
  expect(dl.status()).toBe(200);
  expect((await dl.body()).equals(file)).toBe(true);
});
