import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, seedOrder, sql } from '../../support/api';
import { waitFor } from '../../fixtures/notifications';
import { complete, presign, presignRaw, signedUrl, upload, uploadValid } from '../../support/media';
import { contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp } from '../../fixtures/media';
void [expectError, registerBuyer, registerSeller, seedOrder, sql, waitFor, complete, presign, presignRaw, signedUrl, upload, uploadValid, contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp];
const MB = 1024 * 1024;
const row = (id: string, col: string) => sql(`SELECT ${col} FROM media_files WHERE id='${id}'`);
const issues = async (res: { json(): Promise<any> }) => (await res.json()).error.details.map((d: any) => d.issue);

// media-upload-pipeline-E05
test('E05 purge yatim > 7 hari; media terverifikasi dan terpakai tetap', async ({ request }) => {
  const b = await registerBuyer(request);
  const orphan = (await presign(request, 'buyer', b, 'DISPUTE_PHOTO', 'image/jpeg', jpeg())).media_id;
  const used = await uploadValid(request, 'buyer', b, 'AVATAR', 'image/jpeg', jpeg());
  const o = seedOrder(b.user.id);
  sql(`UPDATE stores SET cover_media_id='${used}' WHERE id='${o.storeId}'`);
  sql(`UPDATE media_files SET created_at = now() - interval '8 days' WHERE id IN ('${orphan}','${used}')`);
  sql(`INSERT INTO jobs (id, job_type, run_at, payload) VALUES (gen_random_uuid(), 'PURGE_ORPHAN_MEDIA', now(), '{}')`);
  await waitFor(() => row(orphan, 'id') === '', 30_000);
  expect(row(used, 'id')).toBe(used);
});
