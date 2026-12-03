## 0. Gate 0
- [ ] 0.1 Gate 0 decisions complete in design.md (matriks purpose per role, aturan `is_private`, setting TTL)

## 1. Layanan media
- [ ] 1.1 TEST matriks purpose per role dan batas mime/ukuran di `backend/tests/media_policy.rs` (N01, N02, N03): see it fail. Then implement `crates/domain/src/media_policy.rs`
- [ ] 1.2 TEST klien S3 presigned POST dengan `content-length-range` dan kunci acak di `backend/tests/media_s3.rs` (M05): see it fail. Then implement `crates/integrations/src/s3.rs`
- [ ] 1.3 TEST presign endpoint buyer dan seller + rate limit di `e2e/tests/media-upload-pipeline/C01.spec.ts`, `C02.spec.ts`, `N01.spec.ts`, `N05.spec.ts`, `M06.spec.ts`: see it fail. Then implement `routes/buyer/media.rs`, `routes/seller/media.rs`
- [ ] 1.4 TEST magic bytes, hash, ukuran, durasi mp4 di `backend/tests/media_verify.rs` (N04, M03, M04, E03): see it fail. Then implement `crates/services/src/media.rs` (tutup [VERIFY] parser mp4)
- [ ] 1.5 TEST complete idempoten dan objek hilang di `e2e/tests/media-upload-pipeline/E01.spec.ts`, `E02.spec.ts`: see it fail. Then implement `complete` handler
- [ ] 1.6 TEST strip EXIF dan pengecualian HANDOVER di `backend/tests/media_exif.rs` (C04, E04): see it fail. Then implement `crates/services/src/media_exif.rs`
- [ ] 1.7 TEST signed URL 60 detik dan kedaluwarsa di `e2e/tests/media-upload-pipeline/C03.spec.ts`, `E06.spec.ts`: see it fail. Then implement `SignedUrlService`, `GET .../url`
- [ ] 1.8 TEST IDOR media di `e2e/tests/media-upload-pipeline/M01.spec.ts`, `M02.spec.ts`: see it fail. Then implement filter `owner_id` di `crates/db/src/media.rs`
- [ ] 1.9 TEST purge yatim di `e2e/tests/media-upload-pipeline/E05.spec.ts`: see it fail. Then implement `purge_orphan_media` dan job `PURGE_ORPHAN_MEDIA`

## 2. After code
- [ ] 2.1 Docs `docs/media.md` (matriks purpose, batas, bucket), regenerasi `openapi/openapi.json`

## 3. Test data
- [ ] 3.1 Fixture berkas `e2e/fixtures/media/*` dan helper `e2e/support/media.ts` (presign, PUT, complete)

## 4. E2E (Playwright)
- [ ] 4.1 `e2e/tests/media-upload-pipeline/*.spec.ts`: 21 skenario C/N/E/M dari spec (project `api`)
- [ ] 4.2 Run twice: `npx playwright test e2e/tests/media-upload-pipeline` green
  - Verified (pending): <n>/<n> PASS, twice

## 5. Local gate
- [ ] 5.1 Full backend suite, lint, `sqlx prepare --check`, kontrak OpenAPI, `cargo audit`

## 6. Deploy
- [ ] 6.1 At the owner's go: buat bucket privat/publik produksi, kebijakan CORS bucket untuk presigned POST, kredensial S3 dari secret manager

## 7. Definition of Done
- [ ] 7.1 openspec/definition-of-done.md passes with evidence (A5m/A6m/A7a = N/A: tanpa UI/mobile)
