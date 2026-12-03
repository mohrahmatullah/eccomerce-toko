## ADDED Requirements

### Requirement: Daftar dan detail pesanan pembeli
Sistem SHALL menampilkan di APK Pembeli daftar pesanan (aktif/riwayat), detail, linimasa dari `order_status_history`, info penjual (nomor tersembunyi sebelum `ACCEPTED`, sesudahnya tombol "Hubungi via WhatsApp" membuka `wa.me`), polling 10 detik di layar aktif dan push FCM.
**FRD**: BUY-ORD-01

#### Scenario: Linimasa
- **WHEN** pembeli membuka detail pesanan `PREPARING`
- **THEN** linimasa menampilkan `PENDING_SELLER`, `ACCEPTED`, `PREPARING` berurutan dengan waktu WIB, tombol "Hubungi via WhatsApp" terlihat
- **E2E**: order-lifecycle-handover-C02 (maestro; android)

#### Scenario: Offline
- **WHEN** jaringan mati di layar daftar
- **THEN** cache terakhir tampil dengan banner "Anda sedang offline" dan tombol aksi mutasi nonaktif
- **E2E**: order-lifecycle-handover-E06 (maestro; android)

### Requirement: Pembatalan oleh pembeli di aplikasi
Sistem SHALL menampilkan dialog alasan (`CHANGED_MIND`, `WRONG_ORDER`, `TOO_LONG`, `OTHER`) dan dampak strike sebelum konfirmasi, sesuai T4/T7/T13.
**FRD**: BUY-ORD-02

#### Scenario: Dampak strike terlihat
- **WHEN** pembeli menekan "Batalkan" 400 detik setelah `ACCEPTED`
- **THEN** dialog menyebut "Pembatalan ini akan mendapat 1 strike" sebelum tombol konfirmasi aktif
- **E2E**: order-lifecycle-handover-C02 (maestro; android)

#### Scenario: Tanpa alasan
- **WHEN** pembeli menekan konfirmasi tanpa memilih alasan
- **THEN** tombol konfirmasi nonaktif dengan pesan "Pilih alasan pembatalan" dan tidak ada request
- **E2E**: order-lifecycle-handover-N06 (maestro; android)

### Requirement: Layar PIN serah-terima pembeli
Sistem SHALL menampilkan saat `OUT_FOR_DELIVERY` PIN besar + QR, hitung mundur masa berlaku, peringatan keamanan, `FLAG_SECURE`; PIN diambil ulang dari server saat app dibuka kembali; setiap pembukaan tercatat.
**FRD**: BUY-ORD-03

#### Scenario: PIN tampil dan diambil ulang
- **WHEN** pembeli membuka layar PIN, menutup app lalu membukanya lagi
- **THEN** PIN yang sama tampil lagi dari server dengan hitung mundur, dan jumlah pembukaan bertambah
- **E2E**: order-lifecycle-handover-C02 (maestro; android)

#### Scenario: PIN kedaluwarsa
- **WHEN** `expires_at` terlewati di layar PIN
- **THEN** PIN disembunyikan dan teks "PIN kedaluwarsa, minta penjual menerbitkan ulang" tampil
- **E2E**: order-lifecycle-handover-E07 (maestro; android)

### Requirement: Konfirmasi pesanan diterima baik
Sistem SHALL menyediakan tombol "Pesanan Diterima Baik" saat `DELIVERED_PAID` yang menjalankan T15 lebih awal dan membuka ulasan.
**FRD**: BUY-ORD-04

#### Scenario: Konfirmasi
- **WHEN** pembeli menekan tombol pada pesanan `DELIVERED_PAID`
- **THEN** status `COMPLETED` dan layar ulasan terbuka
- **E2E**: order-lifecycle-handover-C02 (maestro; android)

### Requirement: Pesanan masuk real-time penjual
Sistem SHALL menampilkan layar "Pesanan Baru" di APK/Web Penjual dengan alarm berulang sampai ditindak, hitung mundur timeout, item, catatan, total tunai, jarak, titik peta; nomor pembeli disamarkan sampai `ACCEPTED`.
**FRD**: SEL-ORD-01

#### Scenario: Alarm dan hitung mundur
- **WHEN** pesanan baru `PENDING_SELLER` tiba lewat push saat app di latar
- **THEN** notifikasi prioritas tinggi berbunyi, layar "Pesanan Baru" menampilkan hitung mundur dari `expires_at`, bunyi berhenti setelah terima atau tolak
- **E2E**: order-lifecycle-handover-C03 (maestro; android)

### Requirement: Terima atau tolak di aplikasi penjual
Sistem SHALL menyediakan tombol Terima dan Tolak (alasan `OUT_OF_STOCK`,`TOO_FAR`,`STORE_BUSY`,`OTHER`); bila terima gagal stok, penjual memilih sesuaikan stok atau tolak.
**FRD**: SEL-ORD-02

#### Scenario: Terima gagal stok
- **WHEN** penjual menekan Terima dan server membalas `409` `INSUFFICIENT_STOCK`
- **THEN** dialog menawarkan "Sesuaikan stok" atau "Tolak pesanan" dan status tetap `PENDING_SELLER`
- **E2E**: order-lifecycle-handover-N04 (playwright; web)

### Requirement: Siapkan dan mulai antar
Sistem SHALL menyediakan aksi "Siapkan" (T6) dan "Mulai antar" (T10) yang meminta GPS asli penjual dan menampilkan penolakan GPS di layar.
**FRD**: SEL-ORD-03

#### Scenario: Mulai antar
- **WHEN** penjual menekan "Mulai antar" di toko
- **THEN** status `OUT_FOR_DELIVERY` tampil dan teks "PIN dikirim ke pembeli" muncul
- **E2E**: order-lifecycle-handover-C03 (maestro; android)

### Requirement: Serah-terima PIN di aplikasi penjual
Sistem SHALL menyediakan input PIN 6 digit atau scan QR, teks "Terima tunai Rp X", GPS otomatis, foto bukti opsional (wajib bila `require_handover_photo` aktif), dan indikator lockout.
**FRD**: SEL-ORD-04

#### Scenario: Lockout terlihat
- **WHEN** penjual memasukkan 5 PIN salah
- **THEN** input dinonaktifkan dengan teks "Terlalu banyak percobaan. Coba lagi 30 menit."
- **E2E**: order-lifecycle-handover-N07 (maestro; android)

### Requirement: Layar pengantaran gagal
Sistem SHALL mengaktifkan tombol "Pengantaran gagal" hanya setelah penjual ≤ `handover_max_distance_m` dari titik antar dan menunggu ≥ `delivery_failed_min_wait_min`, dengan unggah foto, catatan, dan tombol hubungi WA tercatat.
**FRD**: SEL-ORD-05

#### Scenario: Tombol nonaktif
- **WHEN** penjual baru menunggu 5 menit
- **THEN** tombol nonaktif dengan alasan "Tunggu 10 menit lagi"
- **E2E**: order-lifecycle-handover-E08 (maestro; android)

### Requirement: Batal oleh penjual dengan peringatan
Sistem SHALL menampilkan peringatan penalti sebelum konfirmasi batal (T8) dan alasan wajib.
**FRD**: SEL-ORD-06

#### Scenario: Peringatan
- **WHEN** penjual membuka dialog batal pada `PREPARING`
- **THEN** teks "Pembatalan dapat menambah strike" tampil dan konfirmasi menunggu alasan
- **E2E**: order-lifecycle-handover-C04 (playwright; web)

### Requirement: Riwayat dan rekap penjual
Sistem SHALL menyediakan riwayat pesanan dengan filter tanggal/status, total omzet tunai harian dan ekspor CSV, hanya untuk toko sendiri.
**FRD**: SEL-ORD-07

#### Scenario: Ekspor CSV
- **WHEN** penjual memilih rentang tanggal dan menekan "Ekspor CSV"
- **THEN** file berisi hanya pesanan tokonya, kolom `order_code,status,total_amount,delivered_at`, dan total harian sama dengan jumlah `DELIVERED_PAID`/`COMPLETED` hari itu
- **E2E**: order-lifecycle-handover-C04 (playwright; web)

### Requirement: Monitoring pesanan admin
Sistem SHALL menyediakan `/admin/orders` real-time (SSE/polling) dengan filter status/toko/tanggal/kode, detail linimasa, log serah-terima, indikator pesanan macet (`PENDING_SELLER` melewati timeout, `OUT_FOR_DELIVERY` lewat batas) dan "Batalkan paksa" (alasan wajib, dicatat di `admin_audit_logs`, tanpa strike otomatis) untuk `OPS_ADMIN`/`DISPUTE_MEDIATOR`/`SUPER_ADMIN`.
**FRD**: ADM-ORD-01, §6.7

#### Scenario: Batalkan paksa
- **WHEN** `OPS_ADMIN` membatalkan pesanan `PREPARING` dengan alasan "Toko tutup mendadak"
- **THEN** pesanan menjadi `CANCELLED_BY_SELLER` dengan `cancelled_by=ADMIN`, stok kembali, `admin_audit_logs` bertambah, tidak ada strike otomatis
- **E2E**: order-lifecycle-handover-C05 (playwright; web)

#### Scenario: Peran tanpa izin
- **WHEN** `SUPPORT_VIEWER` memanggil `force-cancel`
- **THEN** `403` `FORBIDDEN_ROLE` dan tombol tidak tampil di UI
- **E2E**: order-lifecycle-handover-M05 (playwright; web)

### Requirement: Event real-time pesanan
Sistem SHALL menerbitkan `{order_id,status,version}` ke Redis `ch:orders:{store_id}` dan `ch:orders:admin` setiap transisi dan menyediakan SSE untuk web; polling `updated_since` menjadi fallback bila Redis mati.
**FRD**: §1.4 Real-time, §1.5

#### Scenario: Redis mati
- **WHEN** Redis tidak terjangkau dan penjual memanggil `GET /seller/orders?updated_since=...`
- **THEN** daftar tetap benar dari DB dan tidak ada error 5xx
- **E2E**: order-lifecycle-handover-E02 (playwright; api)

### Requirement: Otorisasi halaman pesanan
Sistem MUST menolak akses halaman/rute pesanan oleh peran yang salah: halaman `/admin/orders` oleh `SELLER` dan `/seller/orders/{id}` milik toko lain menampilkan penolakan dan API `403` `FORBIDDEN_ROLE` atau `404` `NOT_FOUND`.
**FRD**: ADM-ORD-01, SEL-ORD-01, §2.2

#### Scenario: URL langsung
- **WHEN** penjual membuka `/admin/orders` dan `/seller/orders/{id-toko-lain}` langsung
- **THEN** halaman penolakan "Anda tidak berhak mengakses halaman ini." dan "Pesanan tidak ditemukan."
- **E2E**: order-lifecycle-handover-M05 (playwright; web)
