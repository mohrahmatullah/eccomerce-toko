import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, seedOrder, sql } from '../../support/api';
import { waitFor } from '../../fixtures/notifications';
import { complete, presign, presignRaw, signedUrl, upload, uploadValid } from '../../support/media';
import { contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp } from '../../fixtures/media';
void [expectError, registerBuyer, registerSeller, seedOrder, sql, waitFor, complete, presign, presignRaw, signedUrl, upload, uploadValid, contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp];
const MB = 1024 * 1024;
const row = (id: string, col: string) => sql(`SELECT ${col} FROM media_files WHERE id='${id}'`);
const issues = async (res: { json(): Promise<any> }) => (await res.json()).error.details.map((d: any) => d.issue);

// media-upload-pipeline-N05
test('N05 presign ke-31 dalam satu jam kena RATE_LIMITED', async ({ request }) => {
  const b = await registerBuyer(request);
  const f = jpeg();
  const body = { purpose: 'DISPUTE_PHOTO', mime_type: 'image/jpeg', size_bytes: f.length, sha256: sha256(f) };
  for (let i = 0; i < 30; i++) expect((await presignRaw(request, 'buyer', b, body)).status()).toBe(200);
  const res = await presignRaw(request, 'buyer', b, body);
  await expectError(res, 429, 'RATE_LIMITED', 'Terlalu banyak permintaan. Coba lagi nanti.');
  expect(Number(res.headers()['retry-after'])).toBeGreaterThan(0);
  expect(sql(`SELECT count(*) FROM media_files WHERE owner_id='${b.user.id}'`)).toBe('30');
});
