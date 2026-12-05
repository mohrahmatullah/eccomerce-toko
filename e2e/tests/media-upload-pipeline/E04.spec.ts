import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, seedOrder, sql } from '../../support/api';
import { waitFor } from '../../fixtures/notifications';
import { complete, presign, presignRaw, signedUrl, upload, uploadValid } from '../../support/media';
import { contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp } from '../../fixtures/media';
void [expectError, registerBuyer, registerSeller, seedOrder, sql, waitFor, complete, presign, presignRaw, signedUrl, upload, uploadValid, contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp];
const MB = 1024 * 1024;
const row = (id: string, col: string) => sql(`SELECT ${col} FROM media_files WHERE id='${id}'`);
const issues = async (res: { json(): Promise<any> }) => (await res.json()).error.details.map((d: any) => d.issue);

// media-upload-pipeline-E04
test('E04 foto HANDOVER: berkas bersih, koordinat tersimpan terpisah', async ({ request }) => {
  const s = await registerSeller(request);
  const id = await uploadValid(request, 'seller', s, 'HANDOVER', 'image/jpeg', jpeg({ exif: tiffWithGps(-6.2088, 106.8456) }));
  const { url } = (await (await signedUrl(request, 'seller', s, id)).json()).data;
  expect(contains(await (await request.get(url)).body(), 'Exif')).toBe(false);
  const [lat, lon] = sql(`SELECT latitude, longitude FROM media_exif_evidence WHERE media_id='${id}'`).split('|').map(Number);
  expect(Math.abs(lat + 6.2088)).toBeLessThan(0.001);
  expect(Math.abs(lon - 106.8456)).toBeLessThan(0.001);
});
