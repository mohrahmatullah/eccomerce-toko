import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, seedOrder, sql } from '../../support/api';
import { waitFor } from '../../fixtures/notifications';
import { complete, presign, presignRaw, signedUrl, upload, uploadValid } from '../../support/media';
import { contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp } from '../../fixtures/media';
void [expectError, registerBuyer, registerSeller, seedOrder, sql, waitFor, complete, presign, presignRaw, signedUrl, upload, uploadValid, contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp];
const MB = 1024 * 1024;
const row = (id: string, col: string) => sql(`SELECT ${col} FROM media_files WHERE id='${id}'`);
const issues = async (res: { json(): Promise<any> }) => (await res.json()).error.details.map((d: any) => d.issue);

// media-upload-pipeline-N02
test('N02 tipe gif dan foto 6 MB ditolak', async ({ request }) => {
  const b = await registerBuyer(request);
  const f = jpeg();
  const gif = await presignRaw(request, 'buyer', b, { purpose: 'DISPUTE_PHOTO', mime_type: 'image/gif', size_bytes: f.length, sha256: sha256(f) });
  await expectError(gif, 400, 'VALIDATION_ERROR', 'Berkas tidak valid.');
  expect(await issues(gif)).toContain('MIME_NOT_ALLOWED');
  const big = await presignRaw(request, 'buyer', b, { purpose: 'DISPUTE_PHOTO', mime_type: 'image/jpeg', size_bytes: 6 * MB, sha256: sha256(f) });
  expect(big.status()).toBe(400);
  expect(await issues(big)).toContain('SIZE_EXCEEDED');
  expect(sql(`SELECT count(*) FROM media_files WHERE owner_id='${b.user.id}'`)).toBe('0');
});
