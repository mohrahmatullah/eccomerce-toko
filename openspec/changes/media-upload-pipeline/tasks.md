## 0. Gate 0
- [x] 0.1 Gate 0 decisions complete in design.md (matriks purpose per role, aturan `is_private`, setting TTL)
  - Verified 2026-12-05: design.md memuat matriks purpose, aturan is_private, setting [DERIVED] `media_presign_ttl_sec`/`media_signed_url_ttl_sec` (migrasi 0017, skema settings_schema 47 key).

## 1. Layanan media
- [x] 1.1 TEST matriks purpose per role dan batas mime/ukuran di `backend/tests/media_policy.rs` (N01, N02, N03): see it fail. Then implement `crates/domain/src/media_policy.rs`
  - Verified 2026-12-05: `tests/media_policy.rs` N01/N02/N03 merah lalu PASS; `domain/src/media_policy.rs`.
- [x] 1.2 TEST klien S3 presigned POST dengan `content-length-range` dan kunci acak di `backend/tests/media_s3.rs` (M05): see it fail. Then implement `crates/integrations/src/s3.rs`
  - Verified 2026-12-05: `integrations/tests/s3_signing.rs` PASS 3 tes terhadap RustFS asli (rentang ukuran ditegakkan storage, roundtrip, URL kedaluwarsa 403). Diuji di Rust, bukan `media_s3.rs`.
- [x] 1.3 TEST presign endpoint buyer dan seller + rate limit di `e2e/tests/media-upload-pipeline/C01.spec.ts`, `C02.spec.ts`, `N01.spec.ts`, `N05.spec.ts`, `M06.spec.ts`: see it fail. Then implement `routes/buyer/media.rs`, `routes/seller/media.rs`
  - Verified 2026-12-05: Playwright C01, C02, N01, N05, M06 PASS (rute `routes/media.rs`, rate limit 30/jam).
- [x] 1.4 TEST magic bytes, hash, ukuran, durasi mp4 di `backend/tests/media_verify.rs` (N04, M03, M04, E03): see it fail. Then implement `crates/services/src/media.rs` (tutup [VERIFY] parser mp4)
  - Verified 2026-12-05: `media_verify.rs` 7 tes PASS (N04, M03, M04, E03); parser mp4 mvhd + mehd fragmented menutup [VERIFY]; modul `services/src/media_verify.rs` (bukan `media.rs`).
- [x] 1.5 TEST complete idempoten dan objek hilang di `e2e/tests/media-upload-pipeline/E01.spec.ts`, `E02.spec.ts`: see it fail. Then implement `complete` handler
  - Verified 2026-12-05: Playwright E01, E02 PASS; handler `complete` idempoten.
- [x] 1.6 TEST strip EXIF dan pengecualian HANDOVER di `backend/tests/media_exif.rs` (C04, E04): see it fail. Then implement `crates/services/src/media_exif.rs`
  - Verified 2026-12-05: `media_exif.rs` 5 tes PASS (C04, E04); `services/src/media_exif.rs`; Playwright C04/E04 PASS; tabel `media_exif_evidence` (0017). Bukti koordinat di tabel itu, bukan `order_handovers` (belum ada).
- [x] 1.7 TEST signed URL 60 detik dan kedaluwarsa di `e2e/tests/media-upload-pipeline/C03.spec.ts`, `E06.spec.ts`: see it fail. Then implement `SignedUrlService`, `GET .../url`
  - Verified 2026-12-05: Playwright C03, E06 PASS (URL <= 60 dtk, 403 setelah 61 dtk).
- [x] 1.8 TEST IDOR media di `e2e/tests/media-upload-pipeline/M01.spec.ts`, `M02.spec.ts`: see it fail. Then implement filter `owner_id` di `crates/db/src/media.rs`
  - Verified 2026-12-05: Playwright M01, M02 PASS; `db/src/media.rs` memfilter `owner_id`.
- [x] 1.9 TEST purge yatim di `e2e/tests/media-upload-pipeline/E05.spec.ts`: see it fail. Then implement `purge_orphan_media` dan job `PURGE_ORPHAN_MEDIA`
  - Verified 2026-12-05: Playwright E05 PASS; `services::media::purge_orphan_media`, job `PURGE_ORPHAN_MEDIA` (registry 15 tipe, housekeeping harian 4 job).

## 2. After code
- [x] 2.1 Docs `docs/media.md` (matriks purpose, batas, bucket), regenerasi `openapi/openapi.json`
  - Verified 2026-12-05: `docs/media.md`; `openapi/openapi.json`, `web/src/lib/api/schema.d.ts` diregenerasi; Dart `--check` bersih (model tidak berubah).

## 3. Test data
- [x] 3.1 Fixture berkas `e2e/fixtures/media/*` dan helper `e2e/support/media.ts` (presign, PUT, complete)
  - Verified 2026-12-05: `e2e/fixtures/media.ts` (berkas dibangkitkan di memori, tanpa biner besar) dan `e2e/support/media.ts`.

## 4. E2E (Playwright)
- [x] 4.1 `e2e/tests/media-upload-pipeline/*.spec.ts`: 21 skenario C/N/E/M dari spec (project `api`)
  - Verified 2026-12-05: 21 spec C/N/E/M di `e2e/tests/media-upload-pipeline/`.
- [x] 4.2 Run twice: `npx playwright test e2e/tests/media-upload-pipeline` green
  - Verified 2026-12-05: 21/21 PASS, dua kali berturut-turut (`npx playwright test e2e/tests/media-upload-pipeline`).

## 5. Local gate
- [x] 5.1 Full backend suite, lint, `sqlx prepare --check`, kontrak OpenAPI, `cargo audit`
  - Verified 2026-12-05: fmt, clippy -D warnings, lint:routes, sqlx prepare --check, `openspec validate --strict` bersih; `cargo test --workspace --no-fail-fast` 228 tes, satu gagal (lint SQL `AssertSqlSafe` di db/media.rs) diperbaiki lalu `foundation_ci_lints` 7/7 PASS; `cargo audit`: hanya 1 peringatan yang sudah diizinkan.

## 6. Deploy
- [ ] 6.1 At the owner's go: buat bucket privat/publik produksi, kebijakan CORS bucket untuk presigned POST, kredensial S3 dari secret manager

## 7. Definition of Done
- [x] 7.1 openspec/definition-of-done.md passes with evidence (A5m/A6m/A7a = N/A: tanpa UI/mobile)
  - Verified 2026-12-05: Gate 0 PASS (design.md); A1 PASS (validate --strict); A2 PASS (tes ditulis dulu untuk 1.1/1.2/1.4/1.6, Playwright 21 skenario); A3 PASS (workspace 228 tes hijau setelah perbaikan lint); A4 PASS (OpenAPI/TS/Dart); A5 PASS (21/21 dua kali, tanpa sleep tetap kecuali E06 yang memang menunggu 61 dtk); A6 PASS (401/403/404 via API); A5m/A6m/A7a N/A (tanpa UI/mobile); A7 PASS (fmt, clippy, lint:routes, sqlx check); A8 PASS (docs/media.md). Chapter B (B1-B4) dan tugas 6.1 deploy: NEEDS-HUMAN (milik owner).
