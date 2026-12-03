## ADDED Requirements

### Requirement: Presign unggahan dengan batas tipe, ukuran, dan purpose per role
Sistem SHALL menyediakan `POST /buyer/media/presign` dan `POST /seller/media/presign` yang menerima `{purpose, mime_type, size_bytes, sha256}` dan mengembalikan `{media_id, upload_url, headers, expires_in}` hanya bila purpose diizinkan untuk role, mime ∈ {jpeg, png, webp} untuk foto atau mp4 untuk video, foto ≤ 5 MB, video ≤ 30 MB, dan nama objek acak.

**FRD**: SEC-36

#### Scenario: Pembeli menyiapkan foto bukti komplain
- **WHEN** pembeli terautentikasi meminta presign `purpose=DISPUTE_PHOTO`, `image/jpeg`, 2 MB dengan `sha256` benar
- **THEN** respons 200 berisi `media_id`, `upload_url` bertanda tangan dengan `object_key` acak, dan baris `media_files` dibuat `verified_at=NULL`
- **E2E**: media-upload-pipeline-C01 (playwright; api)

#### Scenario: Penjual menyiapkan foto produk
- **WHEN** penjual meminta presign `purpose=PRODUCT`, `image/webp`, 1 MB
- **THEN** respons 200 dan `media_files.owner_id` adalah penjual tersebut
- **E2E**: media-upload-pipeline-C02 (playwright; api)

#### Scenario: Purpose di luar izin role
- **WHEN** pembeli meminta presign `purpose=KTP`
- **THEN** `403 FORBIDDEN_ROLE` "Anda tidak memiliki akses." dan tidak ada baris `media_files` dibuat
- **E2E**: media-upload-pipeline-N01 (playwright; api)

#### Scenario: Tipe atau ukuran tidak valid
- **WHEN** klien meminta presign `image/gif`, atau foto 6 MB, atau video 31 MB
- **THEN** `400 VALIDATION_ERROR` dengan `details[].issue` `MIME_NOT_ALLOWED` atau `SIZE_EXCEEDED` dan tidak ada state berubah
- **E2E**: media-upload-pipeline-N02 (playwright; api), media-upload-pipeline-N03 (playwright; api)

#### Scenario: Kuota presign terlampaui
- **WHEN** satu pengguna meminta presign ke-31 dalam satu jam (batas §6.10: 30/jam)
- **THEN** `429 RATE_LIMITED` "Terlalu banyak permintaan. Coba lagi nanti." dengan `Retry-After` dan tidak ada baris baru
- **E2E**: media-upload-pipeline-N05 (playwright; api)

### Requirement: Penyelesaian unggahan memverifikasi isi berkas
Sistem SHALL, pada `POST /{buyer|seller}/media/{id}/complete`, membaca objek dari storage, memeriksa magic bytes terhadap `mime_type`, ukuran aktual terhadap `size_bytes` dan batas, `sha256`, dan durasi video ≤ 30 detik, lalu mengisi `verified_at`; berkas yang gagal MUST dihapus dari storage dan ditolak.

**FRD**: SEC-36

#### Scenario: Berkas valid terverifikasi
- **WHEN** klien mengunggah JPEG asli ke `upload_url` lalu memanggil `complete`
- **THEN** respons 200 dengan `verified=true` dan `media_files.verified_at` terisi
- **E2E**: media-upload-pipeline-C01 (playwright; api)

#### Scenario: Magic bytes tidak cocok
- **WHEN** berkas executable berekstensi `.jpg` diunggah dengan `mime_type=image/jpeg` lalu `complete`
- **THEN** `400 VALIDATION_ERROR` `details[].issue=MIME_MISMATCH`, objek dihapus, dan `verified_at` tetap kosong
- **E2E**: media-upload-pipeline-N04 (playwright; api)

#### Scenario: Hash atau ukuran aktual berbeda
- **WHEN** isi yang diunggah tidak cocok dengan `sha256` atau lebih besar dari `size_bytes` yang dideklarasikan
- **THEN** `400 VALIDATION_ERROR` `details[].issue=HASH_MISMATCH` atau `SIZE_EXCEEDED`, objek dihapus
- **E2E**: media-upload-pipeline-M03 (playwright; api), media-upload-pipeline-M04 (playwright; api)

#### Scenario: Complete dipanggil dua kali
- **WHEN** `complete` dipanggil ulang pada media yang sudah terverifikasi
- **THEN** respons 200 identik dan `verified_at` tidak berubah
- **E2E**: media-upload-pipeline-E01 (playwright; api)

#### Scenario: Complete tanpa unggahan
- **WHEN** `complete` dipanggil sebelum objek ada di storage
- **THEN** `400 VALIDATION_ERROR` `details[].issue=OBJECT_MISSING` dan `verified_at` tetap kosong
- **E2E**: media-upload-pipeline-E02 (playwright; api)

#### Scenario: Video lebih dari 30 detik
- **WHEN** video mp4 berdurasi 31 detik dan 20 MB diunggah lalu `complete`
- **THEN** `400 VALIDATION_ERROR` `details[].issue=DURATION_EXCEEDED`, objek dihapus
- **E2E**: media-upload-pipeline-E03 (playwright; api)

### Requirement: Pembersihan EXIF dan pengecualian bukti serah-terima
Sistem SHALL menghapus metadata EXIF (termasuk GPS) dari foto saat `complete`, kecuali foto `HANDOVER` dan `DELIVERY_FAIL` yang koordinatnya disimpan terpisah di `order_handovers` / `order_delivery_failures` sebagai bukti.

**FRD**: SEC-36

#### Scenario: GPS dibuang dari foto biasa
- **WHEN** foto produk ber-EXIF GPS diunggah dan diselesaikan
- **THEN** berkas tersimpan tanpa tag EXIF GPS
- **E2E**: media-upload-pipeline-C04 (playwright; api)

#### Scenario: Foto serah-terima menyimpan koordinat terpisah
- **WHEN** foto `HANDOVER` ber-EXIF GPS diselesaikan
- **THEN** berkas dibersihkan dan koordinat EXIF tercatat pada rekam bukti terpisah, bukan pada berkas
- **E2E**: media-upload-pipeline-E04 (playwright; api)

### Requirement: Penyimpanan privat dan signed URL berumur pendek
Sistem SHALL menyimpan KTP, selfie, dan bukti di bucket privat (`is_private=true`), mengeluarkan signed URL baca ≤ 60 detik hanya untuk pemilik (atau admin lewat layanan penandatangan bersama yang dipakai change `store-onboarding-kyc`), dan tidak pernah mengembalikan URL permanen untuk berkas privat.

**FRD**: SEC-36

#### Scenario: Pemilik membaca berkas privat
- **WHEN** penjual meminta `GET /seller/media/{id}/url` untuk selfie KTP miliknya
- **THEN** respons berisi URL dengan masa berlaku ≤ 60 detik dan berkas dapat diunduh dalam masa itu
- **E2E**: media-upload-pipeline-C03 (playwright; api)

#### Scenario: URL kedaluwarsa
- **WHEN** URL dipakai 61 detik setelah diterbitkan
- **THEN** storage menolak dengan 403 dan berkas tidak terunduh
- **E2E**: media-upload-pipeline-E06 (playwright; api)

### Requirement: Kepemilikan media dan pembersihan yatim
Sistem SHALL membatasi `complete` dan permintaan URL pada pemilik media (objek orang lain `404 NOT_FOUND`) dan menyediakan layanan `purge_orphan_media` yang menghapus media tak terverifikasi atau tak terpakai berumur > 7 hari, dipanggil oleh job `PURGE_ORPHAN_MEDIA` dari `platform-foundation`.

**FRD**: SEC-36, SYS-05

#### Scenario: Media orang lain
- **WHEN** pembeli A memanggil `complete` atau meminta URL untuk media milik pembeli B
- **THEN** `404 NOT_FOUND` "Data tidak ditemukan." dan media B tidak berubah
- **E2E**: media-upload-pipeline-M01 (playwright; api), media-upload-pipeline-M02 (playwright; api)

#### Scenario: Purge yatim
- **WHEN** job purge berjalan dengan jam dimajukan 8 hari pada media yang tidak pernah `complete`
- **THEN** baris dan objek terhapus, sedangkan media terverifikasi dan terpakai tetap
- **E2E**: media-upload-pipeline-E05 (playwright; api)

### Requirement: Nama objek tidak dapat ditebak dan autentikasi wajib
Sistem SHALL membuat `object_key` acak (UUID v7 + sufiks acak, tanpa nama berkas pengguna) dan MUST menolak semua endpoint media tanpa autentikasi.

**FRD**: SEC-36

#### Scenario: Kunci objek acak
- **WHEN** dua presign berturut-turut dengan nama berkas sama diminta
- **THEN** `object_key` berbeda dan tidak memuat nama berkas pengguna
- **E2E**: media-upload-pipeline-M05 (playwright; api)

#### Scenario: Tanpa token
- **WHEN** klien anonim memanggil `/buyer/media/presign`
- **THEN** `401 UNAUTHENTICATED` "Autentikasi diperlukan." dan tidak ada baris dibuat
- **E2E**: media-upload-pipeline-M06 (playwright; api)
