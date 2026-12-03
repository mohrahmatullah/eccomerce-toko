## Why
KYC penjual, foto produk, bukti komplain, dan bukti serah-terima semuanya berupa unggahan pengguna. Tanpa pipeline yang seragam (presign, verifikasi isi, pembersihan EXIF, URL berumur pendek) ada risiko berkas berbahaya, kebocoran KTP, dan lokasi pengguna terbaca dari EXIF (FRD SEC-36).

## What Changes
- Endpoint `POST /buyer|seller/media/presign` dan `/{id}/complete`, serta `GET /buyer|seller/media/{id}/url` [DERIVED path] untuk URL baca bertanda tangan.
- Layanan `media` (Rust): validasi tipe/ukuran/hash/durasi, magic bytes, strip EXIF, bucket privat vs publik, layanan penandatangan `SignedUrlService` (≤ 60 detik) yang dipakai ulang oleh admin.
- Layanan `purge_orphan_media` untuk job `PURGE_ORPHAN_MEDIA` (SYS-05).
- Matriks purpose per role (`BUYER`: `DISPUTE_PHOTO`, `DISPUTE_VIDEO`, `AVATAR`; `SELLER`: seluruh purpose lain) [DERIVED].

## Non-goals
- UI picker/kamera dan antrean unggah ulang di APK/web: dikerjakan change fitur yang memakainya (`store-onboarding-kyc`, `catalog-products`, `disputes-refunds`).
- Endpoint admin `GET /admin/stores/{id}/documents/{doc_id}/url` (ADM-STO-01) di `store-onboarding-kyc`; di sini hanya layanan penandatangan.
- Antivirus ClamAV: FRD SEC-36 menyebutnya opsional; ditunda, hook disiapkan `[DERIVED]` tanpa tes.
- Moderasi konten gambar.

## Impact
- Pages per role: tidak ada halaman/layar pada change ini (backend saja).
- APIs / events / data: `/buyer|seller/media/presign`, `/complete`, `/url`; tabel `media_files`; storage S3-compatible (MinIO dev); job `PURGE_ORPHAN_MEDIA`.
- Modules called, events published or consumed: `platform-foundation` (rate limit presign 30/jam, job runner); auth (`AuthBuyer`/`AuthSeller`) dari `auth-rbac-isolation`.
- Builds on (accepted specs, active changes): `platform-foundation`, `auth-rbac-isolation`.
- Platforms: api (Playwright `request` fixture; tanpa UI).
- E2E scenarios: 4 C, 5 N, 6 E, 6 M (Playwright `request` fixture)

## Risks
- Presigned PUT tidak bisa membatasi ukuran: pakai presigned POST policy dengan `content-length-range` (dukungan MinIO/S3) [ASSUMPTION]; `complete` tetap memeriksa ukuran aktual.
- Pemeriksaan durasi video bergantung pada parsing header mp4 (atom `mvhd`): [VERIFY] bahwa pustaka parser yang dipilih menangani mp4 fragmented; fallback tolak.
- EXIF hilang menurunkan orientasi gambar: terapkan rotasi sebelum strip.
