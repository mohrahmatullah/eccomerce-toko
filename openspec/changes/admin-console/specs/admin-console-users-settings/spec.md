## ADDED Requirements

### Requirement: Manajemen pembeli oleh admin
Sistem SHALL menyediakan daftar dan pencarian pembeli (nomor/nama), detail dengan riwayat order, strike dan sengketa, serta aksi Suspend, Aktifkan, Blacklist (alasan wajib, durasi opsional), blokir perangkat, dan tombol Reset strike hanya untuk SUPER_ADMIN; setiap aksi SHALL ditulis ke `admin_audit_logs`.
**FRD**: ADM-USR-01

#### Scenario: OPS_ADMIN menangguhkan pembeli
- **WHEN** OPS_ADMIN menekan Suspend pada pembeli dengan alasan terisi
- **THEN** status akun menjadi `SUSPENDED`, badge "Ditangguhkan" tampil dan satu baris audit tercatat
- **E2E**: admin-console-C03 (playwright; web)

#### Scenario: Suspend tanpa alasan
- **WHEN** admin menekan Suspend dengan alasan kosong
- **THEN** sistem menolak dengan 400 `VALIDATION_ERROR` "Input tidak valid." dan status tidak berubah
- **E2E**: admin-console-N01 (playwright; web)

#### Scenario: Pencarian tanpa hasil
- **WHEN** SUPPORT_VIEWER mencari nama yang tidak ada
- **THEN** halaman menampilkan state kosong tanpa error
- **E2E**: admin-console-E01 (playwright; web)

#### Scenario: Peran tanpa hak mengubah status pembeli
- **WHEN** SUPPORT_VIEWER memanggil `POST /admin/users/{id}/suspend` langsung
- **THEN** sistem menolak dengan 403 `FORBIDDEN_ROLE` "Anda tidak memiliki izin untuk tindakan ini." dan status tidak berubah; di layar tombol aksi tidak tampil
- **E2E**: admin-console-M04 (playwright; api)

### Requirement: Pengaturan global dengan validasi, riwayat, dan rollback
Sistem SHALL menampilkan dan mengubah key `system_settings` (FRD §4.0) hanya oleh SUPER_ADMIN, memvalidasi nilai terhadap rentang pada registri skema, menolak perubahan dengan `expected_updated_at` basi, menulis `system_settings_history`, menginvalidasi cache `cfg:{key}` dan publish `ch:settings`, serta menyediakan rollback satu klik ke nilai sebelumnya yang melewati validasi yang sama.
**FRD**: ADM-CFG-01

#### Scenario: Ubah setting dalam rentang
- **WHEN** SUPER_ADMIN mengubah `radius_global_max_m` ke nilai dalam rentang §4.0 dan lolos re-auth
- **THEN** nilai tersimpan, riwayat bertambah satu baris dan halaman menampilkan nilai baru
- **E2E**: admin-console-C04 (playwright; web)

#### Scenario: Rollback
- **WHEN** SUPER_ADMIN menekan Rollback pada key yang punya riwayat
- **THEN** nilai kembali ke `old_value` terakhir dan riwayat bertambah satu baris
- **E2E**: admin-console-C05 (playwright; web)

#### Scenario: Nilai di luar rentang
- **WHEN** SUPER_ADMIN mengisi `radius_global_max_m` di atas batas atas §4.0
- **THEN** sistem menolak dengan 400 `VALIDATION_ERROR` "Input tidak valid." dan nilai tidak berubah
- **E2E**: admin-console-N02 (playwright; web)

#### Scenario: Rollback tanpa riwayat
- **WHEN** SUPER_ADMIN me-rollback key yang belum pernah diubah
- **THEN** sistem menolak dengan 404 `NOT_FOUND` "Data tidak ditemukan." dan tidak mengubah apa pun
- **E2E**: admin-console-E03 (playwright; api)

#### Scenario: Penyuntingan konkuren
- **WHEN** dua sesi SUPER_ADMIN mengirim PUT dengan `expected_updated_at` yang sama
- **THEN** satu berhasil dan satu ditolak 409 `VERSION_CONFLICT` "Data telah diubah pihak lain. Muat ulang."
- **E2E**: admin-console-E05 (playwright; api)

#### Scenario: Non-SUPER mengubah setting
- **WHEN** OPS_ADMIN membuka `/admin/settings` atau memanggil PUT
- **THEN** halaman dan API menolak dengan 403 `FORBIDDEN_ROLE` dan nilai tidak berubah
- **E2E**: admin-console-M02 (playwright; web)
