import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, seedOrder, sql } from '../../support/api';
import { waitFor } from '../../fixtures/notifications';
import { complete, presign, presignRaw, signedUrl, upload, uploadValid } from '../../support/media';
import { contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp } from '../../fixtures/media';
void [expectError, registerBuyer, registerSeller, seedOrder, sql, waitFor, complete, presign, presignRaw, signedUrl, upload, uploadValid, contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp];
const MB = 1024 * 1024;
const row = (id: string, col: string) => sql(`SELECT ${col} FROM media_files WHERE id='${id}'`);
const issues = async (res: { json(): Promise<any> }) => (await res.json()).error.details.map((d: any) => d.issue);

// media-upload-pipeline-C04
test('C04 GPS dibuang dari foto biasa', async ({ request }) => {
  const s = await registerSeller(request);
  const file = jpeg({ exif: tiffWithGps(-6.2, 106.8) });
  const id = await uploadValid(request, 'seller', s, 'PRODUCT', 'image/jpeg', file);
  const { url } = (await (await signedUrl(request, 'seller', s, id)).json()).data;
  const body = await (await request.get(url)).body();
  expect(contains(body, 'Exif')).toBe(false);
  expect(contains(body, 'xmpmeta')).toBe(false);
  expect(body.subarray(0, 2).equals(Buffer.from([0xff, 0xd8]))).toBe(true);
  expect(sql(`SELECT count(*) FROM media_exif_evidence WHERE media_id='${id}'`)).toBe('0');
});
