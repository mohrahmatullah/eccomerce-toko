import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, seedOrder, sql } from '../../support/api';
import { waitFor } from '../../fixtures/notifications';
import { complete, presign, presignRaw, signedUrl, upload, uploadValid } from '../../support/media';
import { contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp } from '../../fixtures/media';
void [expectError, registerBuyer, registerSeller, seedOrder, sql, waitFor, complete, presign, presignRaw, signedUrl, upload, uploadValid, contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp];
const MB = 1024 * 1024;
const row = (id: string, col: string) => sql(`SELECT ${col} FROM media_files WHERE id='${id}'`);
const issues = async (res: { json(): Promise<any> }) => (await res.json()).error.details.map((d: any) => d.issue);

// media-upload-pipeline-N03
test('N03 video 31 MB ditolak', async ({ request }) => {
  const b = await registerBuyer(request);
  const res = await presignRaw(request, 'buyer', b, { purpose: 'DISPUTE_VIDEO', mime_type: 'video/mp4', size_bytes: 31 * MB, sha256: sha256(mp4(5)) });
  expect(res.status()).toBe(400);
  expect(await issues(res)).toContain('SIZE_EXCEEDED');
});
