# Unggahan media (media-upload-pipeline, SEC-36)

Alur: **presign → POST ke storage → complete → (opsional) url baca**. Semua endpoint wajib token (`/buyer/media/*` = `AuthBuyer`, `/seller/media/*` = `AuthSeller`).

| Endpoint | Fungsi |
|---|---|
| `POST /{buyer\|seller}/media/presign` | `{purpose, mime_type, size_bytes, sha256}` → `{media_id, upload_url, headers, expires_in}`. `headers` adalah field form yang dikirim **sebelum** field `file` pada POST multipart ke `upload_url`. Batas 30/jam per pengguna (`RATE_LIMITED`). |
| `POST /{buyer\|seller}/media/{id}/complete` | Membaca objek, memeriksa magic bytes, ukuran, sha256, dan durasi video; membersihkan EXIF; mengisi `verified_at`. Idempoten. |
| `GET /{buyer\|seller}/media/{id}/url` | Signed URL baca, masa berlaku ≤ 60 detik (`media_signed_url_ttl_sec`). Hanya pemilik; media orang lain `404`. |

## Matriks purpose per role

| Purpose | Pembeli | Penjual | Privat |
|---|---|---|---|
| `DISPUTE_PHOTO`, `DISPUTE_VIDEO` | ya | ya | ya |
| `AVATAR` | ya | ya | tidak |
| `KTP`, `SELFIE`, `HANDOVER`, `DELIVERY_FAIL` | tidak (`403 FORBIDDEN_ROLE`) | ya | ya |
| `STORE`, `PRODUCT` | tidak (`403 FORBIDDEN_ROLE`) | ya | tidak |

## Batas

- Foto: `image/jpeg`, `image/png`, `image/webp`, ≤ 5 MB. Video: `video/mp4`, ≤ 30 MB, ≤ 30 detik, hanya `DISPUTE_VIDEO`.
- Storage menegakkan `content-length-range` 1..batas jenis berkas lewat presigned POST; `complete` memeriksa ulang terhadap `size_bytes` yang dideklarasikan.
- Galat 400 `VALIDATION_ERROR` ("Berkas tidak valid.") dengan `details[].issue`: `MIME_NOT_ALLOWED`, `SIZE_EXCEEDED`, `MIME_MISMATCH`, `HASH_MISMATCH`, `OBJECT_MISSING`, `DURATION_EXCEEDED`. Berkas yang gagal verifikasi dihapus dari storage.

## Bucket dan kunci objek

Satu bucket (`S3_BUCKET`, dev `daridanke-media`) dengan awalan `private/` dan `public/`. Kunci = `{awalan}/{UUID v7}-{16 byte acak hex}`; nama berkas pengguna tidak pernah dipakai. Berkas privat tidak punya URL permanen: hanya signed URL ≤ 60 detik. Konfigurasi dari lingkungan: `S3_ENDPOINT`, `S3_BUCKET`, `S3_ACCESS_KEY`, `S3_SECRET_KEY`, `S3_REGION` (default `us-east-1`); bila tidak lengkap, endpoint media menjawab `503 SERVICE_UNAVAILABLE`.

## EXIF

`complete` membuang EXIF/XMP/teks dari JPEG, PNG, dan WebP tanpa mengubah piksel; hanya tag Orientation (bila ≠ 1) dipertahankan. Untuk `HANDOVER` dan `DELIVERY_FAIL`, koordinat GPS dibaca lebih dulu dan disimpan di `media_exif_evidence` (bukan di berkas).

## Pembersihan yatim

Job harian `PURGE_ORPHAN_MEDIA` (SYS-05) menghapus media yang berumur > 7 hari dan belum terverifikasi atau tidak dirujuk entitas mana pun (`media_in_use()` memeriksa semua FK ke `media_files` dan sampul toko). Media terpakai tidak disentuh. Tanpa S3 terkonfigurasi job gagal terlihat (`S3_NOT_CONFIGURED`).

## Setting [DERIVED]

`media_presign_ttl_sec` = 300, `media_signed_url_ttl_sec` = 60 (maksimum 60).

## Deploy (tugas 6.1, milik owner)

Buat bucket produksi, kebijakan CORS bucket untuk presigned POST (origin web penjual; web mengunggah KYC langsung dari peramban, dev memakai `infra/s3-cors.json`), dan kredensial S3 dari secret manager.
