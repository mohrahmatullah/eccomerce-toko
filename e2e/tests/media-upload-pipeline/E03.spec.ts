import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, seedOrder, sql } from '../../support/api';
import { waitFor } from '../../fixtures/notifications';
import { complete, presign, presignRaw, signedUrl, upload, uploadValid } from '../../support/media';
import { contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp } from '../../fixtures/media';
void [expectError, registerBuyer, registerSeller, seedOrder, sql, waitFor, complete, presign, presignRaw, signedUrl, upload, uploadValid, contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp];
const MB = 1024 * 1024;
const row = (id: string, col: string) => sql(`SELECT ${col} FROM media_files WHERE id='${id}'`);
const issues = async (res: { json(): Promise<any> }) => (await res.json()).error.details.map((d: any) => d.issue);

// media-upload-pipeline-E03
test('E03 video 31 detik / 20 MB -> DURATION_EXCEEDED', async ({ request }) => {
  const b = await registerBuyer(request);
  const v = mp4(31, 20 * MB);
  const p = await presign(request, 'buyer', b, 'DISPUTE_VIDEO', 'video/mp4', v);
  expect((await upload(request, p, v, 'video/mp4')).status()).toBeLessThan(300);
  const c = await complete(request, 'buyer', b, p.media_id);
  expect(c.status()).toBe(400);
  expect(await issues(c)).toContain('DURATION_EXCEEDED');
  expect(row(p.media_id, 'verified_at')).toBe('');
  // video 10 detik lolos
  const ok = mp4(10, 1 * MB);
  expect(await uploadValid(request, 'buyer', b, 'DISPUTE_VIDEO', 'video/mp4', ok)).toBeTruthy();
});
