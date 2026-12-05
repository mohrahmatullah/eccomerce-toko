import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, seedOrder, sql } from '../../support/api';
import { waitFor } from '../../fixtures/notifications';
import { complete, presign, presignRaw, signedUrl, upload, uploadValid } from '../../support/media';
import { contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp } from '../../fixtures/media';
void [expectError, registerBuyer, registerSeller, seedOrder, sql, waitFor, complete, presign, presignRaw, signedUrl, upload, uploadValid, contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp];
const MB = 1024 * 1024;
const row = (id: string, col: string) => sql(`SELECT ${col} FROM media_files WHERE id='${id}'`);
const issues = async (res: { json(): Promise<any> }) => (await res.json()).error.details.map((d: any) => d.issue);

// media-upload-pipeline-M02
test('M02 URL media orang lain -> 404', async ({ request }) => {
  const a = await registerBuyer(request);
  const other = await registerBuyer(request);
  const id = await uploadValid(request, 'buyer', other, 'DISPUTE_PHOTO', 'image/jpeg', jpeg());
  await expectError(await signedUrl(request, 'buyer', a, id), 404, 'NOT_FOUND', 'Data tidak ditemukan.');
});
