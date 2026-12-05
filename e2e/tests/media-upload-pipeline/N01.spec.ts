import { test, expect } from '@playwright/test';
import { expectError, registerBuyer, registerSeller, seedOrder, sql } from '../../support/api';
import { waitFor } from '../../fixtures/notifications';
import { complete, presign, presignRaw, signedUrl, upload, uploadValid } from '../../support/media';
import { contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp } from '../../fixtures/media';
void [expectError, registerBuyer, registerSeller, seedOrder, sql, waitFor, complete, presign, presignRaw, signedUrl, upload, uploadValid, contains, fakeJpeg, jpeg, mp4, sha256, tiffWithGps, webp];
const MB = 1024 * 1024;
const row = (id: string, col: string) => sql(`SELECT ${col} FROM media_files WHERE id='${id}'`);
const issues = async (res: { json(): Promise<any> }) => (await res.json()).error.details.map((d: any) => d.issue);

// media-upload-pipeline-N01
test('N01 purpose di luar izin role ditolak 403', async ({ request }) => {
  const b = await registerBuyer(request);
  const f = jpeg();
  const res = await presignRaw(request, 'buyer', b, { purpose: 'KTP', mime_type: 'image/jpeg', size_bytes: f.length, sha256: sha256(f) });
  await expectError(res, 403, 'FORBIDDEN_ROLE', 'Anda tidak memiliki akses.');
  expect(sql(`SELECT count(*) FROM media_files WHERE owner_id='${b.user.id}'`)).toBe('0');
});
