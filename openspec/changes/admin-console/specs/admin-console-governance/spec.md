## ADDED Requirements

### Requirement: Kelola akun admin
Sistem SHALL mengizinkan hanya SUPER_ADMIN membuat admin (email unik, sub-peran), menonaktifkan, mengubah sub-peran, dan mereset 2FA, dan SHALL menolak penonaktifan SUPER_ADMIN aktif terakhir.
**FRD**: ADM-ACC-01

#### Scenario: Buat dan nonaktifkan admin
- **WHEN** SUPER_ADMIN membuat admin OPS_ADMIN lalu menonaktifkannya
- **THEN** baris tampil berstatus nonaktif dan akun tidak dapat login
- **E2E**: admin-console-C06 (playwright; web)

#### Scenario: Email duplikat
- **WHEN** SUPER_ADMIN membuat admin dengan email yang sudah dipakai
- **THEN** sistem menolak dengan 409 `ALREADY_EXISTS` "Data sudah ada." dan tidak membuat akun
- **E2E**: admin-console-N05 (playwright; web)

#### Scenario: SUPER_ADMIN terakhir
- **WHEN** satu-satunya SUPER_ADMIN aktif dinonaktifkan
- **THEN** sistem menolak dengan 409 `LAST_SUPER_ADMIN` "Super admin terakhir tidak dapat dinonaktifkan." dan akun tetap aktif
- **E2E**: admin-console-E02 (playwright; api)

### Requirement: Audit log read-only dan ekspor
Sistem SHALL menampilkan `admin_audit_logs` hanya untuk SUPER_ADMIN, tanpa jalur ubah atau hapus (hak `UPDATE`/`DELETE` dicabut), dengan filter dan ekspor CSV.
**FRD**: ADM-AUD-01

#### Scenario: Filter dan ekspor
- **WHEN** SUPER_ADMIN memfilter audit per aksi lalu mengekspor
- **THEN** tabel dan file CSV memuat baris yang sama dan tidak ada tombol ubah/hapus
- **E2E**: admin-console-C07 (playwright; web)

#### Scenario: Peran lain menolak
- **WHEN** OPS_ADMIN membuka `/admin/audit`
- **THEN** sistem menolak dengan 403 `FORBIDDEN_ROLE` "Anda tidak memiliki izin untuk tindakan ini." dan tidak mengembalikan data
- **E2E**: admin-console-M02 (playwright; web)

### Requirement: Pengumuman banner
Sistem SHALL mengizinkan SUPER_ADMIN dan OPS_ADMIN [ASSUMPTION] mengelola pengumuman (judul 3–80, isi ≤300, severity, audience, rentang waktu) dan menyediakan `GET /public/announcements` yang hanya memuat pengumuman aktif pada waktu sekarang.
**FRD**: ADM-ANN-01 [DERIVED: API publik]

#### Scenario: Buat pengumuman
- **WHEN** OPS_ADMIN membuat pengumuman aktif
- **THEN** pengumuman tampil di daftar admin dan dikembalikan oleh endpoint publik
- **E2E**: admin-console-C09 (playwright; web)

#### Scenario: Rentang waktu terbalik
- **WHEN** admin mengisi `ends_at` lebih awal dari `starts_at`
- **THEN** sistem menolak dengan 400 `VALIDATION_ERROR` "Input tidak valid." dan tidak membuat baris
- **E2E**: admin-console-N06 (playwright; web)

### Requirement: Laporan CSV
Sistem SHALL menyediakan unduhan CSV `orders`, `stores`, dan `cancellations` [DERIVED] untuk SUPER_ADMIN dan OPS_ADMIN, dengan sel yang diawali `=`, `+`, `-`, atau `@` di-escape agar tidak dieksekusi spreadsheet.
**FRD**: ADM-REP-01

#### Scenario: Unduh orders.csv
- **WHEN** OPS_ADMIN menekan unduh Laporan Pesanan
- **THEN** file CSV terunduh berisi pesanan uji dengan format id-ID
- **E2E**: admin-console-C08 (playwright; web)

#### Scenario: Sel berbahaya di-escape
- **WHEN** nama pembeli berawalan `=` diekspor
- **THEN** selnya diawali `'` dan data aslinya tidak berubah di database
- **E2E**: admin-console-E04 (playwright; api)

#### Scenario: Peran tanpa hak
- **WHEN** DISPUTE_MEDIATOR memanggil `GET /admin/reports/orders.csv`
- **THEN** sistem menolak dengan 403 `FORBIDDEN_ROLE` dan tidak mengirim file
- **E2E**: admin-console-M03 (playwright; web)
