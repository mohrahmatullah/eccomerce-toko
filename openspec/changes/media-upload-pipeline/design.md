## Gate 0 decisions

### Actors and role matrix
| Role | Action | Grant/Refuse |
|---|---|---|
| BUYER | presign `DISPUTE_PHOTO`, `DISPUTE_VIDEO`, `AVATAR` | Grant |
| BUYER | presign `KTP`, `SELFIE`, `STORE`, `PRODUCT`, `HANDOVER`, `DELIVERY_FAIL` | Refuse `403 FORBIDDEN_ROLE` |
| SELLER | presign `KTP`, `SELFIE`, `STORE`, `PRODUCT`, `DISPUTE_PHOTO`, `DISPUTE_VIDEO`, `HANDOVER`, `DELIVERY_FAIL`, `AVATAR` | Grant |
| BUYER / SELLER | `complete` dan `url` untuk media milik sendiri | Grant |
| BUYER / SELLER | `complete` dan `url` untuk media orang lain | Refuse `404 NOT_FOUND` |
| ADMIN | baca media privat lewat `SignedUrlService` (endpoint di `store-onboarding-kyc` dan `disputes-refunds`) | Grant (di change lain) |
| Anonim | semua endpoint media | Refuse `401 UNAUTHENTICATED` |

### Data model
`media_files` dari `platform-foundation` (§5.2): `id, owner_id, purpose, object_key UNIQUE, mime_type, size_bytes, sha256, is_private, verified_at, created_at`. Aturan `is_private`: `true` untuk `KTP, SELFIE, DISPUTE_PHOTO, DISPUTE_VIDEO, HANDOVER, DELIVERY_FAIL`; `false` untuk `STORE, PRODUCT, AVATAR` [ASSUMPTION: publik via URL objek tak dapat ditebak]. Setting baru [DERIVED]: `media_presign_ttl_sec`=300, `media_signed_url_ttl_sec`=60 (FRD SEC-36 "≤60 dtk", maks 60). Batas: foto ≤ 5 MB (jpg/png/webp, BUY-DSP-01 dan SEL-AUTH-01 VAL), video ≤ 30 MB, ≤ 30 detik, mp4 (BUY-DSP-01).

### API / contract table
| Route | Operation | Permission | Notes |
|---|---|---|---|
| POST `/buyer/media/presign` · `/seller/media/presign` | `{purpose, mime_type, size_bytes, sha256}` → `{media_id, upload_url, headers, expires_in}` | `AuthBuyer` / `AuthSeller` | rate limit 30/jam |
| POST `/buyer/media/{id}/complete` · `/seller/media/{id}/complete` | verifikasi magic bytes, ukuran, hash, durasi, strip EXIF | pemilik | idempoten |
| GET `/buyer/media/{id}/url` · `/seller/media/{id}/url` | signed URL baca ≤ 60 dtk | pemilik | [DERIVED] path |

### Errors
| Status | Code | Message | Rule |
|---|---|---|---|
| 400 | `VALIDATION_ERROR` | Berkas tidak valid. | `MIME_NOT_ALLOWED`, `SIZE_EXCEEDED`, `MIME_MISMATCH`, `HASH_MISMATCH`, `OBJECT_MISSING`, `DURATION_EXCEEDED` di `details[].issue` |
| 401 | `UNAUTHENTICATED` | Autentikasi diperlukan. | tanpa token |
| 403 | `FORBIDDEN_ROLE` | Anda tidak memiliki akses. | purpose di luar izin role |
| 404 | `NOT_FOUND` | Data tidak ditemukan. | media orang lain |
| 429 | `RATE_LIMITED` | Terlalu banyak permintaan. Coba lagi nanti. | presign > 30/jam |

### Events
Job `PURGE_ORPHAN_MEDIA` (harian, dari `platform-foundation` SYS-05) memanggil `purge_orphan_media`; log audit pembuatan signed URL admin (`admin_audit_logs`) dicatat di change pemakainya.

### Test data per scenario step
- Pembeli dan penjual uji dari `auth-rbac-isolation` fixture (`e2e/support/auth.ts`).
- Berkas: `e2e/fixtures/media/valid.jpg` (2 MB, EXIF GPS), `valid.webp`, `fake.jpg` (ELF bernama .jpg), `big.jpg` (6 MB), `clip31s.mp4` (31 s, 20 MB), `clip10s.mp4`, `handover-gps.jpg`.
- MinIO dev bucket privat dan publik; Clock yang dapat dimajukan untuk E05; URL kedaluwarsa dengan `media_signed_url_ttl_sec=2` di test untuk E06 (override setting test).
- Dua pembeli A/B untuk M01/M02.

### Design system
- Design reference (ui-ux-pro-max): (gaya bersih v3: Minimalism & Swiss + Soft UI Evolution, kartu berbayangan tanpa garis, satu aksi oranye per layar) `design-system/daridanke/MASTER.md` + `tokens.css` + mockup `design-system/daridanke/mockups.html`: tidak ada layar khusus; ikuti token dan aturan umum. Implementasi harus sesuai; selisih dengan mockup adalah FAIL, bukan kosmetik. Token Tailwind/ThemeData diturunkan dari `tokens.css`.
- Tidak ada UI; Tailwind dan ThemeData tidak dipakai pada change ini.

### Pages (web)
Tidak ada halaman.

### Browser journey
Tidak ada perjalanan browser. Perjalanan API (Playwright `request` fixture):
1. Pembeli presign `DISPUTE_PHOTO`, PUT ke `upload_url`, `complete`, dan harus melihat `verified=true`.
2. Pembeli presign `KTP` dan harus melihat `FORBIDDEN_ROLE`.
3. Klien mengunggah berkas palsu dan harus melihat `MIME_MISMATCH` dan objek terhapus.
4. Penjual meminta URL selfie, mengunduh dalam 60 detik, dan gagal setelahnya.

### E2E scenarios
Runner: Playwright project `api` dengan `request` fixture (tidak ada UI).

| Id | Type | Platform | Role | Page / screen | Steps | Expected | API/DB state | Data |
|---|---|---|---|---|---|---|---|---|
| media-upload-pipeline-C01 | common | api | BUYER | presign+complete | presign DISPUTE_PHOTO, PUT, complete | `verified=true` | `verified_at` terisi | valid.jpg |
| media-upload-pipeline-C02 | common | api | SELLER | presign PRODUCT | presign webp | 200, owner penjual | baris `media_files` | valid.webp |
| media-upload-pipeline-C03 | common | api | SELLER | `GET /seller/media/{id}/url` | minta URL selfie, unduh | berkas terunduh <60 dtk | — | selfie terverifikasi |
| media-upload-pipeline-C04 | common | api | SELLER | complete foto EXIF | upload, complete, unduh | tanpa EXIF GPS | berkas bersih | valid.jpg |
| media-upload-pipeline-N01 | negative | api | BUYER | presign KTP | minta presign KTP | `FORBIDDEN_ROLE` | tanpa baris | akun buyer |
| media-upload-pipeline-N02 | negative | api | SELLER | presign | gif | `VALIDATION_ERROR` MIME_NOT_ALLOWED | tanpa baris | — |
| media-upload-pipeline-N03 | negative | api | SELLER | presign | foto 6 MB / video 31 MB | `VALIDATION_ERROR` SIZE_EXCEEDED | tanpa baris | — |
| media-upload-pipeline-N04 | negative | api | SELLER | complete | ELF bernama .jpg | `VALIDATION_ERROR` MIME_MISMATCH | objek dihapus | fake.jpg |
| media-upload-pipeline-N05 | negative | api | BUYER | presign | 31 permintaan/jam | `RATE_LIMITED` | 30 baris | akun buyer |
| media-upload-pipeline-E01 | edge | api | BUYER | complete | panggil dua kali | 200 identik | `verified_at` tetap | valid.jpg |
| media-upload-pipeline-E02 | edge | api | BUYER | complete | tanpa upload | `VALIDATION_ERROR` OBJECT_MISSING | `verified_at` kosong | — |
| media-upload-pipeline-E03 | edge | api | BUYER | complete video | 31 s | `VALIDATION_ERROR` DURATION_EXCEEDED | objek dihapus | clip31s.mp4 |
| media-upload-pipeline-E04 | edge | api | SELLER | complete HANDOVER | foto ber-GPS | berkas bersih, koordinat terpisah | bukti tersimpan | handover-gps.jpg |
| media-upload-pipeline-E05 | edge | api | sistem | purge | jam +8 hari | yatim terhapus | terverifikasi tetap | media uji |
| media-upload-pipeline-E06 | edge | api | SELLER | URL kedaluwarsa | pakai di detik 61 | 403 storage | — | selfie |
| media-upload-pipeline-M01 | mischief | api | BUYER A | complete | media B | `NOT_FOUND` | B utuh | 2 akun |
| media-upload-pipeline-M02 | mischief | api | BUYER A | url | media privat B | `NOT_FOUND` | — | 2 akun |
| media-upload-pipeline-M03 | mischief | api | BUYER | complete | sha256 salah | `VALIDATION_ERROR` HASH_MISMATCH | objek dihapus | valid.jpg |
| media-upload-pipeline-M04 | mischief | api | BUYER | complete | unggah lebih besar dari deklarasi | `VALIDATION_ERROR` SIZE_EXCEEDED | objek dihapus | big.jpg |
| media-upload-pipeline-M05 | mischief | api | BUYER | presign | nama berkas sama 2× | `object_key` acak dan berbeda | — | — |
| media-upload-pipeline-M06 | mischief | api | anonim | presign | tanpa token | `UNAUTHENTICATED` | tanpa baris | — |

Berkas rencana: `e2e/tests/media-upload-pipeline/<id>.spec.ts`; tes layanan `backend/tests/media_*.rs`.

### Open questions
None. (Parser durasi mp4 dan jenis presigned POST diputuskan sebagai [ASSUMPTION]/[VERIFY] di Risks dan ditutup pada tugas 1.4 sebelum apply bagian durasi.)
