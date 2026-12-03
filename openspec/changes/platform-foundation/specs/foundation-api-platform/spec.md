## ADDED Requirements

### Requirement: Envelope respons dan kode galat standar
Sistem MUST membungkus semua respons dalam envelope `{data, meta}` atau `{error, meta}` dengan `meta.request_id`, memakai kode galat FRD §6.1 (HTTP, `error.code`, pesan id-ID), dan paginasi keyset (`limit` ≤ 50, `cursor` buram).

**FRD**: §6.1

#### Scenario: Sukses memakai envelope
- **WHEN** klien memanggil `GET /api/v1/public/config`
- **THEN** respons 200 `{ "data": {...}, "meta": { "request_id": "<uuid>", "next_cursor": null } }` dan header `X-Request-Id` sama
- **E2E**: platform-foundation-C05 (playwright; api)

#### Scenario: Galat memakai envelope dan kode stabil
- **WHEN** klien memanggil rute yang tidak ada atau mengirim JSON tidak valid
- **THEN** respons `404 NOT_FOUND` atau `400 VALIDATION_ERROR` dalam envelope galat dengan pesan id-ID dan tanpa perubahan state
- **E2E**: platform-foundation-N04 (playwright; api)

#### Scenario: limit melebihi batas
- **WHEN** klien meminta daftar dengan `limit=500`
- **THEN** ditolak `400 VALIDATION_ERROR` dengan `details[0] = {field:"limit", issue:"MAX_50"}`
- **E2E**: platform-foundation-E04 (playwright; api)

### Requirement: Middleware header klien, versi minimum, dan mode pemeliharaan
Sistem MUST menolak klien di bawah `min_app_version.<app>` dengan `426 APP_UPGRADE_REQUIRED` dan, saat `maintenance_mode=true`, mengembalikan `503 MAINTENANCE` terkontrol kecuali `/healthz`, `/readyz` dan `/public/config`.

**FRD**: §6.1

#### Scenario: Versi lama dipaksa upgrade
- **WHEN** klien mengirim `X-App-Version: 0.9.0` dan `min_app_version.buyer` bernilai `1.0.0` ke rute `/buyer/*`
- **THEN** `426 APP_UPGRADE_REQUIRED` "Versi aplikasi terlalu lama. Silakan perbarui." dan tidak ada state berubah
- **E2E**: platform-foundation-N05 (playwright; api)

#### Scenario: Mode pemeliharaan
- **WHEN** `maintenance_mode=true` dan klien memanggil rute bisnis
- **THEN** `503 MAINTENANCE` dengan `Retry-After`, sedangkan `/healthz` tetap 200
- **E2E**: platform-foundation-E05 (playwright; api)

### Requirement: Tipe bersama dan kontrak OpenAPI
Sistem MUST menghasilkan `openapi/openapi.json` dari `utoipa` dengan tipe bersama `GeoPoint`, `GpsFix`, `OrderStatus` (13 nilai), `Envelope`, `ApiError`, sehingga klien TypeScript dan Dart dapat dibangkitkan dan diperiksa kemutakhirannya.

**FRD**: §6.2

#### Scenario: Kontrak mutakhir
- **WHEN** generator OpenAPI dijalankan dan `git diff --exit-code openapi/openapi.json` diperiksa
- **THEN** tidak ada selisih dan `GET /openapi.json` identik dengan berkas
- **E2E**: platform-foundation-C06 (playwright; api)

### Requirement: Endpoint publik
Sistem MUST menyediakan `GET /public/config` (opsi radius, versi minimum, mode pemeliharaan, URL ToS), `GET /public/stats` (cache 10 menit) dan `GET /public/categories` tanpa autentikasi dan tanpa membocorkan data pribadi.

**FRD**: §6.4

#### Scenario: Konfigurasi publik
- **WHEN** klien anonim memanggil `/public/config`
- **THEN** 200 berisi `buyer_radius_options_m` = [1000,3000,5000,10000], `min_app_version` dan `maintenance_mode`
- **E2E**: platform-foundation-C07 (playwright; api)

#### Scenario: Statistik gagal tidak memecah landing
- **WHEN** query statistik gagal
- **THEN** `/public/stats` mengembalikan `503` dalam envelope galat dan `/public/config` tetap 200
- **E2E**: platform-foundation-E06 (playwright; api)

### Requirement: Endpoint operasional
Sistem MUST menyediakan `GET /healthz` (liveness), `GET /readyz` (DB + migrasi), `GET /metrics` (Prometheus, hanya jaringan internal atau Basic Auth) dan `GET /openapi.json`.

**FRD**: §6.9, G16

#### Scenario: Kesiapan dan liveness
- **WHEN** `/healthz` dan `/readyz` dipanggil saat DB hidup
- **THEN** keduanya 200; saat DB mati `/readyz` 503 sedangkan `/healthz` 200
- **E2E**: platform-foundation-C08 (playwright; api)

#### Scenario: Metrics tertutup dari publik
- **WHEN** klien eksternal tanpa Basic Auth memanggil `/metrics`
- **THEN** `401 UNAUTHENTICATED` "Autentikasi diperlukan." dan tidak ada metrik bocor
- **E2E**: platform-foundation-M03 (playwright; api)

### Requirement: Mesin rate limit terpusat
Sistem MUST menegakkan matriks §6.10 melalui Redis (GCRA, skrip Lua atomik): OTP request, OTP verify, login, `POST /buyer/orders`, PIN, discovery 60/mnt, presign 30/jam, admin login, webhook 600/mnt, dan default 120/mnt per user serta 300/mnt per IP. Limit kritis (OTP, PIN, login) MUST fail-closed; limit umum fail-open dengan limit lokal.

**FRD**: §6.10

#### Scenario: Melewati batas default
- **WHEN** satu pengguna mengirim 121 permintaan dalam satu menit
- **THEN** permintaan ke-121 mendapat `429 RATE_LIMITED` "Terlalu banyak permintaan. Coba lagi nanti." dengan header `Retry-After`
- **E2E**: platform-foundation-N06 (playwright; api)

#### Scenario: Redis mati
- **WHEN** Redis tidak terjangkau
- **THEN** endpoint OTP menolak (fail-closed) dengan `429 RATE_LIMITED` [ASSUMPTION: kode yang dipakai FRD untuk penolakan limit] sedangkan discovery tetap melayani dengan limit lokal
- **E2E**: platform-foundation-E07 (playwright; api)

### Requirement: Registry kunci Redis dan degradasi ke database
Sistem MUST membuat semua kunci Redis hanya lewat registry `cache/keys.rs` dengan TTL wajib (jitter ±10%), tidak menyimpan PIN, NIK, token mentah, atau telepon utuh, dan degradasi ke DB saat Redis mati.

**FRD**: §1.5, §1.4

#### Scenario: Semua kunci punya TTL
- **WHEN** suite memindai kunci yang dibuat setelah menjalankan alur cache
- **THEN** setiap kunci memiliki TTL > 0 dan tidak ada nilai berisi PIN, NIK atau nomor telepon utuh
- **E2E**: platform-foundation-M04 (cargo-test; api)

#### Scenario: Invalidasi konsisten
- **WHEN** admin mengubah setting lalu klien membaca `/public/config`
- **THEN** nilai baru terlihat dalam ≤ 1 detik (kunci `cfg:*` dihapus dan `ch:settings` dipublikasi)
- **E2E**: platform-foundation-C09 (playwright; api)

### Requirement: Idempotensi permintaan mutasi
Sistem MUST menegakkan header `Idempotency-Key` (UUID) pada endpoint yang mewajibkannya, memakai Redis `SET NX` sebagai jalur cepat dan tabel `idempotency_keys` sebagai pemutus.

**FRD**: G15, SEC-35

#### Scenario: Pengulangan mengembalikan hasil sama
- **WHEN** permintaan bermutasi dikirim dua kali dengan `Idempotency-Key` dan payload sama
- **THEN** kedua kali mengembalikan respons yang sama, kedua dengan `Idempotent-Replay: true`, dan hanya satu efek tersimpan
- **E2E**: platform-foundation-C10 (playwright; api)

#### Scenario: Kunci sama, payload berbeda
- **WHEN** kunci yang sama dipakai dengan payload lain
- **THEN** `422 IDEMPOTENCY_KEY_REUSED` "Kunci idempotensi sudah dipakai untuk permintaan lain." dan state tidak berubah
- **E2E**: platform-foundation-N07 (playwright; api)

#### Scenario: Permintaan paralel
- **WHEN** dua permintaan identik dikirim bersamaan
- **THEN** tepat satu efek tersimpan dan yang lain menerima hasil yang sama
- **E2E**: platform-foundation-E08 (playwright; api)

### Requirement: Validasi input ketat
Sistem MUST memakai `serde` + `validator` dengan `deny_unknown_fields`, menolak field tak dikenal dan panjang atau rentang tidak valid dengan `400 VALIDATION_ERROR`, serta menyanitasi teks bebas (buang karakter kontrol, batasi panjang).

**FRD**: SEC-30

#### Scenario: Field tak dikenal ditolak
- **WHEN** klien mengirim body dengan field tambahan `is_admin: true`
- **THEN** `400 VALIDATION_ERROR` dengan `details[].issue = "UNKNOWN_FIELD"` dan tidak ada state berubah
- **E2E**: platform-foundation-M05 (playwright; api)

### Requirement: SQL hanya terparametrisasi
Sistem MUST memakai `sqlx` terparametrisasi atau `query!`; CI MUST gagal bila ada penyambungan string SQL dan bila metadata `cargo sqlx prepare` tidak mutakhir.

**FRD**: SEC-31

#### Scenario: Lint CI mendeteksi SQL string
- **WHEN** sebuah berkas Rust menyisipkan `format!("SELECT ... {}", input)` ke `sqlx::query`
- **THEN** pemeriksaan CI `sql-concat-lint` gagal dan melaporkan berkas serta baris
- **E2E**: platform-foundation-M06 (cargo-test; api)

### Requirement: Header keamanan dan CORS
Sistem MUST menambahkan HSTS, `X-Content-Type-Options`, `Referrer-Policy`, `Permissions-Policy` (geolocation hanya origin sendiri), CSP ketat berbasis nonce di web, dan CORS allowlist origin web saja.

**FRD**: SEC-33

#### Scenario: Header ada pada setiap respons
- **WHEN** klien memanggil rute apa pun
- **THEN** respons memuat `Strict-Transport-Security`, `X-Content-Type-Options: nosniff`, `Referrer-Policy`, dan `Permissions-Policy`
- **E2E**: platform-foundation-C11 (playwright; api)

#### Scenario: Origin asing ditolak CORS
- **WHEN** preflight datang dari `https://evil.example` ke `/api/v1/public/config`
- **THEN** respons tanpa `Access-Control-Allow-Origin` untuk origin tersebut
- **E2E**: platform-foundation-M07 (playwright; api)

### Requirement: Batas ukuran, waktu, dan konkurensi
Sistem MUST membatasi body JSON 1 MB, timeout permintaan 15 detik, dan concurrency limit `tower`.

**FRD**: SEC-34

#### Scenario: Body terlalu besar
- **WHEN** klien mengirim JSON 2 MB
- **THEN** `400 VALIDATION_ERROR` dengan `details[0].issue = "BODY_TOO_LARGE"` dan tidak ada state berubah
- **E2E**: platform-foundation-N08 (playwright; api)

### Requirement: Otorisasi rute terproteksi dan teks id-ID
Sistem MUST menolak rute grup terproteksi tanpa extractor autentikasi (lint CI) dan MUST mengembalikan semua pesan galat dalam id-ID.

**FRD**: §6.1

#### Scenario: Rute terproteksi tanpa token
- **WHEN** klien memanggil `GET /api/v1/buyer/cart` tanpa `Authorization`
- **THEN** `401 UNAUTHENTICATED` "Autentikasi diperlukan." dan tidak ada data bocor
- **E2E**: platform-foundation-M08 (playwright; api)
