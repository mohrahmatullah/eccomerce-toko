## ADDED Requirements

### Requirement: Kontrak OpenAPI lengkap (DOD-01)
Backend SHALL menerbitkan `/openapi.json` valid yang memuat setiap rute pada tabel FRD §6.3–6.9, dengan daftar rute sumber di `e2e/fixtures/frd-routes.json`.
**FRD**: §7.9 butir 1 [DERIVED: id DOD-01]

#### Scenario: Semua rute ada
- **WHEN** suite membandingkan `/openapi.json` dengan `frd-routes.json`
- **THEN** skema valid dan tidak ada rute FRD yang hilang
- **E2E**: hardening-release-C03 (playwright; api)

### Requirement: Migrasi bersih (DOD-02)
Migrasi SHALL berjalan bersih dua kali berturut-turut pada PostgreSQL 16 + PostGIS 3 kosong dan `cargo sqlx prepare --check` SHALL lulus.
**FRD**: §7.9 butir 2 [DERIVED: id DOD-02]

#### Scenario: DB kosong
- **WHEN** CI menjalankan migrasi pada kontainer baru
- **THEN** semua migrasi sukses dan skema identik pada proses kedua
- **E2E**: hardening-release-C02 (ci-script; ci)

### Requirement: Tabel transisi teruji eksaustif (DOD-03)
Uji state machine SHALL mencakup setiap transisi valid pada tabel T1–T21 dan setiap pasangan status tidak valid, dan hasil `OrderStateMachine` SHALL sama dengan trigger DB `enforce_order_transition` (termasuk `DELIVERY_FAILED → DISPUTED` per review R2).
**FRD**: §7.9 butir 3, §3.3 [DERIVED: id DOD-03]

#### Scenario: Eksaustif
- **WHEN** suite menguji semua pasangan dari 13 status
- **THEN** pasangan valid diterima, sisanya ditolak, dan domain serta trigger sepakat
- **E2E**: hardening-release-E03 (ci-script; ci)

#### Scenario: Transisi tidak valid lewat API
- **WHEN** klien memaksa order `COMPLETED` kembali ke `PENDING_SELLER`
- **THEN** sistem menolak dengan 409 `INVALID_STATE_TRANSITION` "Transisi status tidak diizinkan." dan status tidak berubah
- **E2E**: hardening-release-N08 (playwright; api)

### Requirement: Matriks IDOR dan RBAC (DOD-04)
Suite SHALL menguji setiap pasangan role × endpoint FRD §6 terhadap matriks §2.2: peran tidak berhak SHALL ditolak 403, objek milik orang lain SHALL menghasilkan 404, dan token dari audiens salah SHALL ditolak.
**FRD**: §7.9 butir 4, §2.2, SEC-32 [DERIVED: id DOD-04]

#### Scenario: Matriks penuh
- **WHEN** suite menjalankan semua sel matriks dengan fixture `world`
- **THEN** setiap sel mengembalikan status yang diharapkan tanpa mengubah data
- **E2E**: hardening-release-C04 (playwright; api)

#### Scenario: Cookie admin di rute pembeli
- **WHEN** sesi admin memanggil rute `/buyer/*`
- **THEN** sistem menolak dengan 403 `AUDIENCE_MISMATCH` "Sesi tidak berlaku untuk aplikasi ini."
- **E2E**: hardening-release-M01 (playwright; api)

#### Scenario: Membaca order pembeli lain
- **WHEN** pembeli A meminta order pembeli B
- **THEN** sistem menolak dengan 404 `NOT_FOUND` "Data tidak ditemukan."
- **E2E**: hardening-release-M02 (playwright; api)

### Requirement: Checkout idempoten dan atomik, balapan terkendali (DOD-05)
Sistem SHALL menghasilkan tepat satu order untuk permintaan checkout paralel ber-`Idempotency-Key` sama, tepat satu keberhasilan untuk accept ganda, dan paling banyak 5 percobaan PIN terhitung pada serangan paralel.
**FRD**: §7.9 butir 5, SEC-35, §3.5 [DERIVED: id DOD-05]

#### Scenario: Checkout paralel
- **WHEN** 10 permintaan `POST /buyer/orders` berkunci sama dikirim bersamaan
- **THEN** satu order terbentuk dan lainnya mengembalikan respons replay yang sama
- **E2E**: hardening-release-E02 (playwright; api)

#### Scenario: Accept ganda
- **WHEN** dua `accept` dikirim bersamaan untuk order yang sama
- **THEN** satu berhasil 200, satu ditolak 409 `VERSION_CONFLICT`, dan stok dikurangi sekali
- **E2E**: hardening-release-E01 (playwright; api)

#### Scenario: Brute force PIN paralel
- **WHEN** 20 PIN salah dikirim paralel pada satu order
- **THEN** paling banyak 5 terhitung, sisanya 423 `PIN_LOCKED` "Terlalu banyak percobaan. Coba lagi 30 menit.", dan `attempts` ≤ 5
- **E2E**: hardening-release-N07 (playwright; api)

### Requirement: Worker teruji dengan jam yang dapat dimajukan (DOD-06)
Setiap tipe job pada SYS-01 SHALL teruji dengan `Clock` yang dimajukan, idempoten, dan dengan retry eksponensial sampai `FAILED`.
**FRD**: §7.9 butir 6, SYS-01 [DERIVED: id DOD-06]

#### Scenario: Semua tipe job
- **WHEN** suite memajukan `Clock` untuk tiap tipe job
- **THEN** efek yang diharapkan terjadi sekali dan menjalankan ulang tidak mengubah hasil
- **E2E**: hardening-release-E04 (ci-script; ci)

### Requirement: Klien menangani semua kode error (DOD-07)
Mapper kesalahan di Flutter (kedua APK) dan Svelte SHALL memiliki entri untuk setiap kode di `openapi/error_codes.json`, dan uji SHALL gagal bila ada kode tanpa entri.
**FRD**: §7.9 butir 7, §6.1 [DERIVED: id DOD-07]

#### Scenario: Semua kode terpetakan
- **WHEN** uji membandingkan `error_codes.json` dengan mapper Dart dan TS
- **THEN** setiap kode memiliki pesan id-ID
- **E2E**: hardening-release-C17 (ci-script; ci)

#### Scenario: Entri hilang
- **WHEN** satu entri mapper dihapus
- **THEN** uji gagal menyebut kode yang hilang
- **E2E**: hardening-release-N06 (ci-script; ci)

### Requirement: Dua APK terisolasi (DOD-08)
Kedua APK SHALL memiliki `applicationId` dan sertifikat penandatangan berbeda, dan token atau refresh token satu APK SHALL ditolak pada rute APK lain; pasangan `X-App-Id`/`aud` yang salah SHALL ditolak 401 `AUDIENCE_MISMATCH` (review A17).
**FRD**: §7.9 butir 8, §2.3, G6 [DERIVED: id DOD-08]

#### Scenario: Identitas APK berbeda
- **WHEN** CI memeriksa kedua APK dengan `apksigner` dan `aapt`
- **THEN** `applicationId` dan SHA-256 sertifikat berbeda
- **E2E**: hardening-release-C05 (ci-script; ci)

#### Scenario: Token silang
- **WHEN** token pembeli memanggil `/seller/*` atau token penjual memanggil `/buyer/*`
- **THEN** sistem menolak dengan 403 `AUDIENCE_MISMATCH` "Sesi tidak berlaku untuk aplikasi ini." dan tidak mengubah data
- **E2E**: hardening-release-N03 (playwright; api)

#### Scenario: Header dipalsukan
- **WHEN** token penjual dikirim dengan `X-App-Id` aplikasi pembeli
- **THEN** sistem menolak dengan 401 `AUDIENCE_MISMATCH` "Sesi tidak berlaku untuk aplikasi ini."
- **E2E**: hardening-release-M03 (playwright; api)

#### Scenario: Refresh token silang
- **WHEN** refresh token penjual dikirim ke `/auth/buyer/refresh`
- **THEN** sistem menolak dan token family tidak berubah
- **E2E**: hardening-release-M04 (playwright; api)

#### Scenario: Klaim JWT tidak konsisten
- **WHEN** token berklaim `aud=daridanke-buyer` dan `role=SELLER` memanggil rute apa pun
- **THEN** sistem menolak dengan 403 `AUDIENCE_MISMATCH` dan tidak mengubah data
- **E2E**: hardening-release-M05 (playwright; api)

### Requirement: Performa dan skala terukur (NFR-01, NFR-03)
Sistem SHALL memenuhi anggaran §7.5: p95 discovery ≤ 300 ms pada 5.000 toko, p95 endpoint lain ≤ 200 ms, checkout ≤ 500 ms, cold start aplikasi < 3 dtk; dan worker serta API SHALL berjalan multi-instance tanpa pemrosesan ganda (`SKIP LOCKED`, pool maks 20 per instance).
**FRD**: §7.5 Performa, §7.5 Skalabilitas [DERIVED: id NFR-01, NFR-03]

#### Scenario: Anggaran latensi
- **WHEN** k6 menjalankan profil discovery dan checkout pada seed 5.000 toko
- **THEN** p95 berada dalam anggaran dan laporan k6 tersimpan
- **E2E**: hardening-release-E06 (ci-script; ci)

#### Scenario: Cold start
- **WHEN** CI mengukur `am start -W` lima kali pada kedua APK
- **THEN** median waktu start < 3000 ms
- **E2E**: hardening-release-C07 (ci-script; ci)

#### Scenario: Dua worker dan dua API
- **WHEN** dua worker dan dua instance API memproses antrean bersama
- **THEN** tidak ada job atau notifikasi diproses dua kali
- **E2E**: hardening-release-E05 (ci-script; ci)

### Requirement: Observabilitas terverifikasi (NFR-05)
Sistem SHALL mengekspos metrik Prometheus (order per status, latensi, error, antrean outbox, job lag, rasio gagal WA) dan aturan alert (job lag > 60 dtk, WA gagal > 10%, 5xx > 1%, sengketa lewat SLA) yang lolos `promtool check rules`.
**FRD**: §7.5 Observability [DERIVED: id NFR-05]

#### Scenario: Metrik dan alert ada
- **WHEN** CI membaca `/metrics` dan memvalidasi berkas aturan
- **THEN** seluruh seri dan aturan yang disebut ada dan valid
- **E2E**: hardening-release-E09 (ci-script; ci)

### Requirement: Kompatibilitas perangkat dan peramban (NFR-06)
Aplikasi SHALL berjalan di Android 8.0+ (API 26) dan web SHALL berfungsi di Chromium, Firefox, dan WebKit pada viewport ≥ 320 px.
**FRD**: §7.5 Kompatibilitas [DERIVED: id NFR-06]

#### Scenario: Tiga peramban
- **WHEN** Playwright membuka landing dan login pada 320 px di tiga peramban
- **THEN** halaman tampil tanpa scroll horizontal
- **E2E**: hardening-release-C08 (playwright; web)

#### Scenario: Android API 26
- **WHEN** kedua APK debug dibuka di AVD API 26
- **THEN** layar utama tampil tanpa crash
- **E2E**: hardening-release-C18 (maestro; android)

### Requirement: Aksesibilitas WCAG AA dan target sentuh (NFR-07)
Halaman web kunci SHALL bebas pelanggaran axe-core WCAG AA tingkat serius/kritis, dan kontrol Flutter SHALL memenuhi target sentuh ≥ 48 dp.
**FRD**: §7.5 Aksesibilitas [DERIVED: id NFR-07]

#### Scenario: axe pada halaman kunci
- **WHEN** axe-core memindai `/`, `/seller/login`, `/admin/login`, `/seller/dashboard`, `/admin/dashboard`
- **THEN** tidak ada pelanggaran serius/kritis
- **E2E**: hardening-release-C09 (playwright; web)

#### Scenario: Target sentuh
- **WHEN** widget test Flutter menjalankan `androidTapTargetGuideline`
- **THEN** semua kontrol interaktif ≥ 48 dp
- **E2E**: hardening-release-C19 (ci-script; ci)

### Requirement: Lokalisasi id-ID (NFR-08)
Semua klien SHALL memformat Rupiah sebagai `Rp 12.500` dan tanggal sebagai `02 Des 2026, 17.00 WIB`, diuji di Rust, TypeScript, dan Dart.
**FRD**: §7.5 Lokalisasi [DERIVED: id NFR-08]

#### Scenario: Format konsisten
- **WHEN** ketiga suite unit memformat 12500 dan 2026-12-02T10:00:00Z
- **THEN** hasilnya `Rp 12.500` dan `02 Des 2026, 17.00 WIB`
- **E2E**: hardening-release-C10 (ci-script; ci)

### Requirement: Perilaku offline (NFR-09)
APK Pembeli SHALL menampilkan data cache terakhir dengan banner offline dan menonaktifkan aksi mutasi saat tidak ada jaringan; shell PWA penjual SHALL tetap tampil (diuji di `seller-landing-dashboard`).
**FRD**: §7.5 Offline [DERIVED: id NFR-09]

#### Scenario: Pembeli offline
- **WHEN** pembeli mematikan jaringan lalu membuka Beranda
- **THEN** `offline_banner` dan daftar cache terakhir tampil
- **E2E**: hardening-release-C11 (maestro; android)

### Requirement: Inventaris jenis pengujian (NFR-10)
Repo SHALL memuat uji unit (Rust/Dart/TS), integrasi API dengan Postgres nyata, E2E Playwright, `integration_test` Flutter, uji properti state machine, uji IDOR/RBAC, k6, dan uji balapan, diverifikasi `scripts/check-test-inventory.sh`.
**FRD**: §7.5 Pengujian [DERIVED: id NFR-10]

#### Scenario: Semua jenis ada
- **WHEN** CI menjalankan skrip inventaris
- **THEN** setiap jenis pengujian memiliki minimal satu berkas dan skrip lulus
- **E2E**: hardening-release-C16 (ci-script; ci)
