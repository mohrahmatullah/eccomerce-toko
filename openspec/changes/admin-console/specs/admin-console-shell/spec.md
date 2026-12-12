## ADDED Requirements

### Requirement: Navigasi dan guard per sub-peran admin
Sistem SHALL menampilkan di `/admin` hanya menu yang diizinkan matriks sub-peran (SUPER_ADMIN, OPS_ADMIN, DISPUTE_MEDIATOR, SUPPORT_VIEWER) dan SHALL menolak akses URL langsung ke halaman terlarang dengan halaman "Akses ditolak" dan API 403 `FORBIDDEN_ROLE`.
**FRD**: ADM-AUTH-01 (sisi UI), §2.2 [DERIVED]

#### Scenario: SUPER_ADMIN melihat semua menu
- **WHEN** SUPER_ADMIN membuka `/admin/dashboard`
- **THEN** seluruh 13 entri menu tampil dan setiap halaman terbuka
- **E2E**: admin-console-C02 (playwright; web)

#### Scenario: Sub-peran lain hanya melihat menu miliknya
- **WHEN** SUPPORT_VIEWER, OPS_ADMIN, atau DISPUTE_MEDIATOR membuka tiap menu, lewat navigasi maupun URL langsung
- **THEN** menu yang tidak diizinkan tidak tampil dan URL langsungnya menampilkan "Anda tidak memiliki izin untuk tindakan ini." dengan API 403 `FORBIDDEN_ROLE` tanpa mengubah data
- **E2E**: admin-console-M01, admin-console-M02, admin-console-M03 (playwright; web)

#### Scenario: Token bukan admin ditolak
- **WHEN** token Bearer pembeli memanggil `GET /admin/dashboard/summary`
- **THEN** sistem menolak dengan 403 `AUDIENCE_MISMATCH` "Sesi tidak berlaku untuk aplikasi ini." dan tidak mengubah apa pun
- **E2E**: admin-console-M05 (playwright; api)

### Requirement: Proteksi CSRF dan header keamanan pada web admin
Sistem SHALL menolak setiap mutasi admin tanpa `X-CSRF-Token` yang valid dan SHALL mengirim CSP ber-nonce tanpa inline script dari `hooks.server.ts`.
**FRD**: ADM-AUTH-01 (cookie + CSRF), SEC-33 [DERIVED]

#### Scenario: Mutasi tanpa CSRF ditolak
- **WHEN** SUPER_ADMIN mengirim `PUT /admin/settings/{key}` tanpa header `X-CSRF-Token`
- **THEN** sistem menolak dengan 403 `CSRF_INVALID` "Token CSRF tidak valid." dan nilai tidak berubah
- **E2E**: admin-console-M06 (playwright; api)

### Requirement: Verifikasi ulang untuk aksi sensitif
Sistem SHALL meminta verifikasi ulang TOTP (token `X-Reauth-Token`, berlaku `reauth_ttl_sec` [DERIVED]) sebelum mengubah atau me-rollback pengaturan global dan sebelum aksi sensitif lain dari SEC-03.
**FRD**: SEC-03 (re-auth; bagian UI/langkah) [DERIVED]

#### Scenario: Aksi sensitif tanpa re-auth ditolak
- **WHEN** SUPER_ADMIN memanggil `PUT /admin/settings/{key}` tanpa `X-Reauth-Token`
- **THEN** sistem menolak dengan 401 `REAUTH_REQUIRED` "Verifikasi ulang diperlukan." dan nilai tidak berubah
- **E2E**: admin-console-N03 (playwright; api)

#### Scenario: TOTP re-auth salah
- **WHEN** SUPER_ADMIN memasukkan kode TOTP salah di modal re-auth
- **THEN** sistem menolak dengan 422 `OTP_INVALID` "Kode verifikasi salah." dan tidak menerbitkan token
- **E2E**: admin-console-N04 (playwright; web)

### Requirement: Dashboard ringkasan admin
Sistem SHALL menyediakan `GET /admin/dashboard/summary` dan halaman `/admin/dashboard` untuk semua sub-peran berisi pesanan hari ini/berjalan, GMV, tingkat batal, rata-rata waktu respons penjual, sengketa terbuka dan SLA, toko menunggu approval, kegagalan WA 24 jam, dan insiden mock GPS; seluruh teks id-ID dan Rupiah berformat `Rp 12.500`.
**FRD**: ADM-DASH-01

#### Scenario: Dashboard terisi
- **WHEN** SUPER_ADMIN membuka `/admin/dashboard` dengan data pesanan uji
- **THEN** setiap kartu KPI menampilkan angka sesuai data dan summary mengembalikan 200
- **E2E**: admin-console-C01 (playwright; web)

#### Scenario: Pembeli tidak boleh membaca summary
- **WHEN** akun non-admin memanggil endpoint summary
- **THEN** sistem menolak dengan 403 `AUDIENCE_MISMATCH` dan tidak mengembalikan data
- **E2E**: admin-console-M05 (playwright; api)

### Requirement: Halaman flag fraud admin
Sistem SHALL menyediakan halaman `/admin/fraud-flags` (menu "Flag fraud", terlihat oleh semua sub-peran admin, hanya baca) yang memuat `GET /admin/fraud-flags` dan menampilkan waktu, jenis, subjek, detail, dan status (titik + teks) tiap flag, dengan filter status (`OPEN` bawaan, `REVIEWED`) dan jenis; halaman SHALL menampilkan state kosong bila tidak ada flag dan pesan server bila API menolak.
**FRD**: SEC-24 ("tandai untuk admin"), ADM-FRD-01 [DERIVED]; frd-review A79

#### Scenario: Flag terbuka tampil untuk admin
- **WHEN** SUPPORT_VIEWER membuka `/admin/fraud-flags` dan ada flag `OPEN` jenis `MOCK_GPS_REPEAT`
- **THEN** baris flag tampil dengan jenis "GPS palsu berulang", subjek, detail, dan status "Terbuka"
- **E2E**: admin-console-C11 (playwright; web)

#### Scenario: Tiap menu admin terbuka satu per satu
- **WHEN** SUPER_ADMIN mengklik menu Pesanan, Toko, Sengketa, Log WA, Flag fraud, Ulasan, Template WA, dan Kategori secara bergantian
- **THEN** URL berpindah ke halaman menu itu dan judul halamannya tampil
- **E2E**: admin-console-C10 (playwright; web)
