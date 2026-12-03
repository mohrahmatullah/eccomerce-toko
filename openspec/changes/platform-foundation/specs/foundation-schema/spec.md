## ADDED Requirements

### Requirement: Migrasi skema bersih di PostgreSQL 16 + PostGIS 3
Sistem MUST menyediakan migrasi `sqlx migrate` yang membangun seluruh DDL FRD §5.2 pada database kosong tanpa galat dan maju-saja (forward-only).

**FRD**: §5.2, G12

#### Scenario: Database kosong dimigrasi sampai head
- **WHEN** `sqlx migrate run` dijalankan pada database PostgreSQL 16 + PostGIS 3 baru
- **THEN** semua tabel, enum, indeks GiST/GIN dan trigger §5.2 ada, dan `GET /readyz` melaporkan `migrations: head`
- **E2E**: platform-foundation-C01 (playwright; api)

#### Scenario: Migrasi ulang tidak mengubah apa pun
- **WHEN** `sqlx migrate run` dijalankan kedua kali
- **THEN** tidak ada migrasi yang diterapkan dan skema identik
- **E2E**: platform-foundation-E01 (cargo-test sqlx::test; api)

### Requirement: Trigger transisi status order
Sistem MUST menolak di level database setiap perubahan `orders.status` di luar pasangan yang diizinkan, termasuk `DELIVERY_FAILED → DISPUTED` (T21, keputusan R2), dan menaikkan `version` pada transisi sah.

**FRD**: G1, §5.2

#### Scenario: Semua pasangan sah diterima
- **WHEN** baris order diubah ke setiap pasangan status pada daftar trigger §5.2 (22 pasangan)
- **THEN** update berhasil dan `version` bertambah 1
- **E2E**: platform-foundation-C02 (cargo-test sqlx::test; api)

#### Scenario: Pasangan tidak sah ditolak
- **WHEN** order berstatus `COMPLETED` diubah ke `PENDING_SELLER`
- **THEN** database menolak dengan `INVALID_STATE_TRANSITION` (SQLSTATE P0001) dan baris tidak berubah
- **E2E**: platform-foundation-N01 (cargo-test sqlx::test; api)

### Requirement: Tabel audit append-only
Sistem MUST mencabut `UPDATE` dan `DELETE` pada `admin_audit_logs`, `order_status_history` dan `system_settings_history` untuk role aplikasi.

**FRD**: G12, §5.2

#### Scenario: UPDATE atau DELETE audit ditolak
- **WHEN** role aplikasi menjalankan `UPDATE admin_audit_logs` atau `DELETE FROM order_status_history`
- **THEN** database menolak dengan `permission denied` dan data tidak berubah
- **E2E**: platform-foundation-M01 (cargo-test sqlx::test; api)

### Requirement: Query spasial discovery memakai indeks GiST
Sistem MUST menyediakan fungsi repository `discover_stores` yang menerapkan aturan `eligible` dua arah (`ST_DWithin` terhadap filter pembeli dan terhadap `LEAST(delivery_radius_m, radius_global_max_m)`) dengan urutan `(distance_m, id)` dan keyset.

**FRD**: §5.3

#### Scenario: Toko di luar salah satu radius tidak muncul
- **WHEN** toko ACTIVE radius 3000 m berjarak 4000 m dari titik pembeli dengan filter 5000 m
- **THEN** toko tidak muncul; toko berjarak 2000 m muncul dengan `distance_m` terurut naik
- **E2E**: platform-foundation-E02 (cargo-test sqlx::test; api)

#### Scenario: Rencana kueri memakai indeks
- **WHEN** `EXPLAIN` dijalankan pada query discovery dengan 5.000 toko
- **THEN** rencana memuat `stores_loc_gix` (bukan seq scan penuh)
- **E2E**: platform-foundation-E03 (cargo-test sqlx::test; api)

### Requirement: Seed wajib dan CLI pembuatan SUPER_ADMIN
Sistem MUST menyemai semua key `system_settings` §4.0 (termasuk key `[DERIVED]` dari `openspec/frd-review.md`), kategori awal, `wa_templates` §SYS-02, dan menyediakan CLI `admin:create` untuk SUPER_ADMIN pertama tanpa password di seed.

**FRD**: §5.4, §4.0

#### Scenario: Seed lengkap
- **WHEN** migrasi `9000_seed` dijalankan
- **THEN** setiap key §4.0 ada dengan nilai default FRD, 7 kategori awal ada, dan tidak ada baris `users` ber-role ADMIN
- **E2E**: platform-foundation-C03 (playwright; api)

#### Scenario: CLI membuat SUPER_ADMIN
- **WHEN** `cargo run -p api -- admin:create --email ops@example.test` dijalankan dengan password dari prompt
- **THEN** terbentuk satu user `ADMIN/SUPER_ADMIN` dengan `totp_enabled=false` dan hash argon2id; menjalankan ulang dengan email sama ditolak `ALREADY_EXISTS`
- **E2E**: platform-foundation-N02 (cargo-test; api)

### Requirement: Validasi, riwayat, dan cache pengaturan global
Sistem MUST memvalidasi setiap perubahan `system_settings` terhadap rentang §4.0, menulis `system_settings_history` (siapa, nilai lama/baru, waktu), dan menginvalidasi cache `cfg:{key}` serta publish `ch:settings`.

**FRD**: §4.0

#### Scenario: Perubahan dalam rentang
- **WHEN** `radius_global_max_m` diubah ke 8000 (rentang 2000–25000)
- **THEN** nilai tersimpan, satu baris riwayat dibuat, `cfg:radius_global_max_m` dihapus dan `ch:settings` dipublikasi
- **E2E**: platform-foundation-C04 (cargo-test; api)

#### Scenario: Perubahan di luar rentang ditolak
- **WHEN** `radius_global_max_m` diubah ke 30000
- **THEN** ditolak `400 VALIDATION_ERROR` "Nilai di luar rentang yang diizinkan." dan nilai serta riwayat tidak berubah
- **E2E**: platform-foundation-N03 (cargo-test; api)

### Requirement: Otorisasi akses data dan teks id-ID pada lapisan skema
Sistem MUST membatasi role aplikasi database pada hak minimum, dan semua pesan galat skema yang sampai ke pengguna MUST berbahasa id-ID dengan kode stabil.

**FRD**: §5.2, §6.1

#### Scenario: Role aplikasi tidak punya hak DDL
- **WHEN** role aplikasi menjalankan `DROP TABLE users`
- **THEN** ditolak oleh database dan tabel tetap ada
- **E2E**: platform-foundation-M02 (cargo-test sqlx::test; api)
