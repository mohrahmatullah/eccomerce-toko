import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, seedOrder, sql } from '../../support/api';
import { waitFor } from '../../fixtures/notifications';
import { complete, presign, presignRaw, signedUrl, upload, uploadValid } from '../../support/media';
import { contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp } from '../../fixtures/media';
void [expectError, registerBuyer, registerSeller, seedOrder, sql, waitFor, complete, presign, presignRaw, signedUrl, upload, uploadValid, contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp];
const MB = 1024 * 1024;
const row = (id: string, col: string) => sql(`SELECT ${col} FROM media_files WHERE id='${id}'`);
const issues = async (res: { json(): Promise<any> }) => (await res.json()).error.details.map((d: any) => d.issue);

// media-upload-pipeline-M06
test('M06 tanpa token -> 401 dan tidak ada baris', async ({ request }) => {
  const sha = sha256(Buffer.from(`anonim-${Math.random()}`));
  const res = await request.post('/api/v1/buyer/media/presign', {
    headers: { 'X-App-Id': 'com.daridanke.buyer', 'X-App-Version': '1.0.0' },
    data: { purpose: 'DISPUTE_PHOTO', mime_type: 'image/jpeg', size_bytes: 10, sha256: sha },
  });
  await expectError(res, 401, 'UNAUTHENTICATED', 'Autentikasi diperlukan.');
  expect(sql(`SELECT count(*) FROM media_files WHERE sha256 = decode('${sha}','hex')`)).toBe('0');
});
