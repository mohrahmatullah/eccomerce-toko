## ADDED Requirements

### Requirement: Monolit modular dengan mode api, worker, all dan antrean job Postgres
Sistem MUST menyediakan satu binary `api` dengan flag `--mode api|worker|all`, serta runner job yang membaca tabel `jobs` dengan `FOR UPDATE SKIP LOCKED` (interval 5 detik, batch 50), handler idempoten, retry eksponensial maksimal 8 kali, dan dead-letter `FAILED`.

**FRD**: §1.4, G1

#### Scenario: Dua worker tidak mengambil job yang sama
- **WHEN** dua worker berjalan dan satu job `PENDING` jatuh tempo
- **THEN** tepat satu worker memprosesnya dan statusnya menjadi `DONE` satu kali
- **E2E**: platform-foundation-C12 (cargo-test sqlx::test; api)

#### Scenario: Job gagal berulang masuk dead-letter
- **WHEN** handler gagal 8 kali berturut-turut
- **THEN** job berstatus `FAILED` dengan `last_error` terisi dan metrik alert dinaikkan
- **E2E**: platform-foundation-N09 (cargo-test sqlx::test; api)

#### Scenario: Job dengan dedupe_key sama
- **WHEN** dua job dibuat dengan `dedupe_key` yang sama
- **THEN** hanya satu baris tersimpan
- **E2E**: platform-foundation-E09 (cargo-test sqlx::test; api)

### Requirement: Housekeeping terjadwal
Sistem MUST menjalankan job `PURGE_EXPIRED_OTP`, `PURGE_EXPIRED_TOKENS`, arsip log > 12 bulan, penghapusan media draft yatim > 7 hari (memanggil layanan media), dan backup harian; retensi bukti sengketa 24 bulan tidak boleh terhapus.

**FRD**: SYS-05

#### Scenario: Purge OTP dan token kedaluwarsa
- **WHEN** job `PURGE_EXPIRED_OTP` dan `PURGE_EXPIRED_TOKENS` berjalan dengan jam yang dapat dimajukan (`Clock` trait)
- **THEN** baris kedaluwarsa terhapus dan baris aktif tetap
- **E2E**: platform-foundation-C13 (cargo-test; api)

#### Scenario: Data retensi tidak dihapus
- **WHEN** job arsip berjalan pada data bukti sengketa berumur 23 bulan
- **THEN** data tetap ada
- **E2E**: platform-foundation-E10 (cargo-test; api)

### Requirement: Anggaran non-fungsional terukur
Sistem MUST memenuhi anggaran §7.5 yang diukur dengan k6 pada seed 5.000 toko: p95 discovery ≤ 300 ms, p95 endpoint lain ≤ 200 ms, checkout ≤ 500 ms, dan p95 diperiksa di CI terjadwal.

**FRD**: §7.5

#### Scenario: Anggaran discovery lolos
- **WHEN** skrip k6 `discovery.js` berjalan pada seed 5.000 toko
- **THEN** p95 ≤ 300 ms, jika tidak pemeriksaan gagal dengan angka terukur
- **E2E**: platform-foundation-C14 (k6; api)

### Requirement: Lingkungan, infrastruktur, dan runbook
Sistem MUST menyediakan `infra/docker-compose.yml` (Postgres+PostGIS, Redis 7, MinIO), `.env.example` lengkap tanpa default rahasia, konfigurasi 12-factor untuk `dev`/`staging`/`prod`, dan runbook (WA down, DB failover, rollback pengaturan, pencabutan massal sesi).

**FRD**: §7.7, G16

#### Scenario: Stack lokal naik dari nol
- **WHEN** `docker compose -f infra/docker-compose.yml up -d` dijalankan lalu migrasi dan API dijalankan
- **THEN** `/readyz` 200 dan MinIO bucket privat tersedia
- **E2E**: platform-foundation-C15 (playwright; api)

#### Scenario: Konfigurasi rahasia hilang
- **WHEN** API dijalankan tanpa `DATABASE_URL` atau kunci JWT
- **THEN** proses berhenti dengan galat konfigurasi yang menyebut nama variabel dan tidak ada default rahasia dipakai
- **E2E**: platform-foundation-N10 (cargo-test; api)

### Requirement: Kerangka backend, CI, dan pembangkitan kontrak
Sistem MUST menyediakan workspace Rust sesuai §8.1 (crates `api`, `domain`, `cache`, `db`, `services`, `integrations`, `worker`, `dto`, `cli`), pipeline CI (fmt, clippy, test, `cargo audit`/`cargo deny`, `sqlx prepare --check`, pemeriksaan kontrak), dan pembangkitan `openapi/openapi.json`.

**FRD**: §8.1, SEC-39

#### Scenario: CI gagal pada kerentanan atau kontrak usang
- **WHEN** PR mengubah DTO tanpa meregenerasi `openapi/openapi.json`
- **THEN** langkah CI kontrak gagal dengan selisih ditampilkan
- **E2E**: platform-foundation-M09 (cargo-test; api)

### Requirement: Pembatasan akses operasional dan teks id-ID
Sistem MUST membatasi `/metrics` dan CLI admin pada operator, dan semua pesan yang tampil ke pengguna dari modul runtime MUST id-ID.

**FRD**: §6.9, §7.7

#### Scenario: CLI admin hanya lewat shell operator
- **WHEN** klien HTTP mencoba memanggil `/admin:create`
- **THEN** `404 NOT_FOUND` dan tidak ada akun dibuat
- **E2E**: platform-foundation-M10 (playwright; api)
