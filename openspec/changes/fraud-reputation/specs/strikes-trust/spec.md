## ADDED Requirements

### Requirement: Pembuatan strike transaksional
Sistem SHALL membuat baris `strikes` dalam transaksi yang sama dengan transisi terkait (T7, T8, T9, T12, T18, T19, refund default, mock GPS) dengan `code`, `points`, `expires_at = created_at + strike_decay_days` (90 hari `[DERIVED]`) dan pengecualian alasan terbukti (`BUYER_UNREACHABLE`/`ADDRESS_INVALID`).
**FRD**: SYS-04, G9, SEC-22

#### Scenario: Batal terlambat pembeli
- **WHEN** pembeli membatalkan 301 detik setelah `ACCEPTED` (`buyer_free_cancel_window_sec`=300)
- **THEN** satu strike `BUYER_LATE_CANCEL` `points=1` dibuat dengan `expires_at` 90 hari dari sekarang dalam transaksi yang sama dengan transisi
- **E2E**: fraud-reputation-C01 (playwright; api)

#### Scenario: Pengecualian terbukti
- **WHEN** penjual membatalkan (T8) dengan alasan `BUYER_UNREACHABLE` dan log chat/panggilan membuktikannya
- **THEN** tidak ada strike `SELLER_CANCEL`
- **E2E**: fraud-reputation-E05 (playwright; api)

#### Scenario: Rollback transisi
- **WHEN** transaksi transisi gagal setelah strike dihitung
- **THEN** tidak ada strike tersisa
- **E2E**: fraud-reputation-C01 (playwright; api)

### Requirement: Blokir COD pembeli
Sistem SHALL menyetel `buyer_profiles.cod_blocked_until = now + cod_ban_days` (7 hari `[DERIVED]` dari §4.0) bila pembeli mencapai `strike_threshold_cod_ban` (3) strike aktif dalam 30 hari, dan checkout ditolak `403` `COD_BLOCKED` "COD Anda diblokir sampai {tanggal}."
**FRD**: SEC-22, SYS-04, §4.0 `strike_threshold_cod_ban`

#### Scenario: Strike ketiga
- **WHEN** pembeli menerima strike ketiga dalam 30 hari pada 2026-12-02 10:00
- **THEN** `cod_blocked_until` = 2026-12-09 10:00; `POST /buyer/checkout/quote` mengembalikan `eligible=false` dengan alasan `COD_BLOCKED` dan `POST /buyer/orders` `403` `COD_BLOCKED`
- **E2E**: fraud-reputation-C02 (playwright; api)

#### Scenario: Banner di aplikasi
- **WHEN** pembeli yang diblokir membuka checkout di APK
- **THEN** banner "COD Anda diblokir sampai 09 Des 2026" tampil dan tombol Pesan nonaktif
- **E2E**: fraud-reputation-C07 (maestro; android)

### Requirement: Pelepasan blokir COD
Sistem SHALL menjalankan job `RELEASE_COD_BAN` pada `cod_blocked_until` yang mengosongkan blokir bila tidak ada strike baru yang memperpanjangnya.
**FRD**: SYS-01 (`RELEASE_COD_BAN`), SEC-22

#### Scenario: Tujuh hari berlalu
- **WHEN** `Clock` melewati `cod_blocked_until`
- **THEN** `cod_blocked_until` null dan checkout kembali `eligible`; bila strike baru datang sebelumnya job `SKIPPED` dan blokir diperpanjang
- **E2E**: fraud-reputation-C02 (playwright; api)

### Requirement: Suspend dan blacklist progresif pembeli
Sistem SHALL menyetel akun pembeli `SUSPENDED` (review admin) pada `strike_threshold_suspend` (5) strike aktif, dan memulai blacklist pada ≥7 strike (`strike_threshold_blacklist`=7 `[DERIVED]`) atau pengulangan/penipuan terbukti; login akun `SUSPENDED` menjawab `403` `ACCOUNT_SUSPENDED` dengan alasan dan tanggal berakhir.
**FRD**: SEC-22, SYS-04, §4.0 `strike_threshold_suspend`

#### Scenario: Strike kelima dan ketujuh
- **WHEN** pembeli mencapai 5 lalu 7 strike aktif
- **THEN** pada 5 status `SUSPENDED` dengan `status_reason`; pada 7 baris `blacklists` PHONE dan DEVICE dibuat dan login `403` `ACCOUNT_BLACKLISTED` "Akun diblokir."
- **E2E**: fraud-reputation-E02 (playwright; api)

#### Scenario: Login saat suspend
- **WHEN** pembeli `SUSPENDED` sampai 2026-12-20 login
- **THEN** `403` `ACCOUNT_SUSPENDED` "Akun Anda ditangguhkan sampai 20 Des 2026. Alasan: …"
- **E2E**: fraud-reputation-N03 (playwright; api)

### Requirement: Peluruhan strike
Sistem SHALL membuat strike tidak dihitung setelah `expires_at` (90 hari) dan menjalankan `STRIKE_DECAY` untuk menghitung ulang efek (COD ban, peringatan, tier) tanpa menghapus baris riwayat.
**FRD**: SEC-22 (kedaluwarsa 90 hari), SYS-04, SYS-01 (`STRIKE_DECAY`)

#### Scenario: Batas hari ke-89 dan ke-91
- **WHEN** strike berumur 89 hari lalu 91 hari dihitung untuk ambang
- **THEN** pada 89 hari masih aktif, pada 91 hari tidak dihitung; baris tetap ada; strike berumur 31 hari tidak dihitung untuk ambang jendela 30 hari tetapi masih aktif untuk ambang suspend
- **E2E**: fraud-reputation-E01 (playwright; api)

### Requirement: Efek strike penjual
Sistem SHALL menurunkan peringkat discovery penjual bila rasio auto-cancel+penolakan > 30% dengan minimal 10 pesanan dalam 14 hari, memberi peringatan pada ≥3 strike dalam 30 hari, dan menyuspend otomatis toko pada ≥5 strike untuk ditinjau admin.
**FRD**: SYS-04, SEC-22

#### Scenario: Rasio 36 persen
- **WHEN** toko punya 11 pesanan dalam 14 hari dengan 4 auto-cancel/tolak (36%)
- **THEN** `store.demoted=true` dan toko muncul di bawah toko sejenis pada urutan default discovery
- **E2E**: fraud-reputation-E03 (playwright; api)

#### Scenario: Pesanan kurang dari 10
- **WHEN** toko punya 9 pesanan dengan 5 batal (56%)
- **THEN** tidak ada penurunan peringkat
- **E2E**: fraud-reputation-E03 (playwright; api)

#### Scenario: Strike ketiga dan kelima
- **WHEN** penjual menerima strike ke-3 lalu ke-5 dalam 30 hari
- **THEN** ke-3: notifikasi peringatan; ke-5: toko `SUSPENDED` otomatis dan masuk antrean review admin
- **E2E**: fraud-reputation-E04 (playwright; api)

### Requirement: Tier kepercayaan pembeli
Sistem SHALL menaikkan `trust` dari `NEW` ke `REGULAR` setelah ≥5 pesanan selesai tanpa strike, dan ke `TRUSTED` setelah ≥20 pesanan selesai dengan rating baik (`trusted_min_avg_rating` `[VERIFY]`, usulan 4,5 ditetapkan owner), dan menurunkan tier bila strike aktif.
**FRD**: SYS-04

#### Scenario: Naik ke REGULAR
- **WHEN** pembeli `NEW` menyelesaikan pesanan ke-5 tanpa strike aktif
- **THEN** `trust='REGULAR'` dan batas COD naik sesuai tier
- **E2E**: fraud-reputation-C03 (playwright; api)

### Requirement: Batas nilai COD per tier
Sistem SHALL menolak checkout bila `total_amount` melebihi batas tier: `NEW` ≤ `cod_max_amount_new_buyer` (Rp150.000), `TRUSTED` ≤ `cod_max_amount_trusted` (Rp1.000.000), `REGULAR` ≤ `cod_max_amount_regular` `[VERIFY]` (nilai antara, ditetapkan owner).
**FRD**: SEC-21, SEC-22, §4.0

#### Scenario: Melebihi batas NEW
- **WHEN** pembeli `NEW` mengkuotasi pesanan total 150001
- **THEN** `eligible=false` alasan `COD_LIMIT_EXCEEDED`; membuat pesanan `422` `COD_LIMIT_EXCEEDED` "Nilai COD melebihi batas akun Anda (Rp150.000)."
- **E2E**: fraud-reputation-N02 (playwright; api)

#### Scenario: TRUSTED lolos
- **WHEN** pembeli `TRUSTED` mengkuotasi total 900000
- **THEN** `eligible=true`
- **E2E**: fraud-reputation-C03 (playwright; api)

### Requirement: Strike penjual terlihat
Sistem SHALL menyediakan `GET /seller/strikes` yang hanya mengembalikan strike toko milik penjual pemanggil (tanpa parameter pemilik) dengan kode, alasan, tanggal, kedaluwarsa, dan layar/halaman "Strike" di APK dan Web Penjual.
**FRD**: SYS-04, §6.6 `/seller/strikes`, SEL-DASH-01 (data strike aktif)

#### Scenario: Daftar strike
- **WHEN** penjual dengan 2 strike aktif membuka halaman Strike
- **THEN** dua baris tampil dengan kode `SELLER_AUTO_CANCEL`, tanggal, dan "Kedaluwarsa 02 Mar 2027"
- **E2E**: fraud-reputation-C04 (playwright; web)

#### Scenario: Di aplikasi
- **WHEN** penjual membuka layar Strike di APK
- **THEN** daftar sama tampil, kosong menampilkan "Belum ada strike"
- **E2E**: fraud-reputation-C06 (maestro; android)

### Requirement: Reset strike oleh SUPER_ADMIN
Sistem SHALL menyediakan `POST /admin/users/{id}/strikes/reset` hanya untuk `SUPER_ADMIN` dengan `reason` wajib, menandai strike aktif dibatalkan, menghitung ulang efek (blokir COD dilepas), dan menulis `admin_audit_logs`.
**FRD**: ADM-USR-01 (reset strike), §6.7

#### Scenario: Reset dengan alasan
- **WHEN** `SUPER_ADMIN` mereset pembeli dengan 3 strike dan blokir COD aktif, alasan "Banding diterima"
- **THEN** strike aktif menjadi dibatalkan, `cod_blocked_until` null, audit log bertambah
- **E2E**: fraud-reputation-E09 (playwright; api)

#### Scenario: Peran atau alasan salah
- **WHEN** `OPS_ADMIN` memanggil reset, atau `SUPER_ADMIN` tanpa `reason`
- **THEN** `403` `FORBIDDEN_ROLE` atau `400` `VALIDATION_ERROR` "Alasan wajib diisi." dan strike tidak berubah
- **E2E**: fraud-reputation-N01 (playwright; api)

### Requirement: Jalur banding
Sistem SHALL menyediakan `POST /me/appeals` `{reason}` `[DERIVED]` untuk akun `SUSPENDED`/diblokir COD sehingga admin dapat meninjau (SEC-22 "selalu ada jalur banding").
**FRD**: SEC-22

#### Scenario: Banding
- **WHEN** pembeli `SUSPENDED` mengirim banding dengan alasan 20 karakter
- **THEN** `201` baris `account_appeals` `OPEN`; alasan kosong `400` `VALIDATION_ERROR` "Alasan banding wajib diisi."
- **E2E**: fraud-reputation-N05 (playwright; api)

### Requirement: Otorisasi data reputasi
Sistem MUST menolak token `BUYER` pada `/seller/strikes` dengan `403` `FORBIDDEN_ROLE` dan tidak pernah mengembalikan strike pengguna lain walau parameter pemilik dikirim; halaman `/seller/strikes` ditolak untuk sesi admin.
**FRD**: SYS-04, §2.2

#### Scenario: Token pembeli
- **WHEN** token pembeli memanggil `GET /seller/strikes`
- **THEN** `403` `FORBIDDEN_ROLE` "Anda tidak berhak mengakses ini."
- **E2E**: fraud-reputation-N04 (playwright; api)

#### Scenario: Parameter pemilik palsu
- **WHEN** penjual A memanggil `GET /seller/strikes?user_id=<id penjual B>`
- **THEN** hanya strike milik A yang dikembalikan
- **E2E**: fraud-reputation-M03 (playwright; api)

#### Scenario: URL langsung oleh admin
- **WHEN** sesi admin membuka `/seller/strikes`
- **THEN** halaman penolakan "Anda tidak berhak mengakses halaman ini."
- **E2E**: fraud-reputation-M04 (playwright; web)
