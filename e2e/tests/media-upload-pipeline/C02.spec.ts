import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, seedOrder, sql } from '../../support/api';
import { waitFor } from '../../fixtures/notifications';
import { complete, presign, presignRaw, signedUrl, upload, uploadValid } from '../../support/media';
import { contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp } from '../../fixtures/media';
void [expectError, registerBuyer, registerSeller, seedOrder, sql, waitFor, complete, presign, presignRaw, signedUrl, upload, uploadValid, contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp];
const MB = 1024 * 1024;
const row = (id: string, col: string) => sql(`SELECT ${col} FROM media_files WHERE id='${id}'`);
const issues = async (res: { json(): Promise<any> }) => (await res.json()).error.details.map((d: any) => d.issue);

// media-upload-pipeline-C02
test('C02 penjual menyiapkan foto produk', async ({ request }) => {
  const s = await registerSeller(request);
  const p = await presign(request, 'seller', s, 'PRODUCT', 'image/webp', webp(1 * MB));
  expect(row(p.media_id, 'owner_id')).toBe(s.user.id);
  expect(row(p.media_id, 'is_private')).toBe('f');
  expect(row(p.media_id, 'object_key')).toMatch(/^public\//);
});
