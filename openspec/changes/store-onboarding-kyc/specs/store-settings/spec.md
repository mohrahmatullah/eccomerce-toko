## ADDED Requirements

### Requirement: Radius maksimal pengantaran
**FRD**: SEL-STO-01
Sistem SHALL membiarkan penjual mengatur `delivery_radius_m` dalam `[radius_global_min_m, radius_global_max_m]`, menampilkan pratinjau lingkaran di peta, dan menerapkannya hanya untuk pesanan baru (pesanan berjalan memakai `store_radius_snapshot_m`).

#### Scenario: Ubah radius valid
- **WHEN** penjual mengubah radius ke nilai dalam batas global
- **THEN** `PUT /seller/store/radius` sukses dan cache `store:{id}:card` dihapus
- **E2E**: store-onboarding-kyc-C04 (playwright; web)

#### Scenario: Radius di luar batas
- **WHEN** penjual mengirim radius di atas `radius_global_max_m`
- **THEN** sistem menolak dengan 400 `VALIDATION_ERROR` "Radius harus antara batas minimum dan maksimum." dan radius lama tetap
- **E2E**: store-onboarding-kyc-N05 (playwright; api)

### Requirement: Buka/tutup toko dan jam operasional
**FRD**: SEL-STO-02
Sistem SHALL menghitung status buka efektif = `is_open_manual` AND (`closed_until` kosong atau lewat) AND dalam `store_hours` (zona waktu toko), mendukung "tutup sementara sampai jam X", dan menutup toko otomatis setelah `auto_close_after_missed_orders` pesanan berturut-turut `missed` [DERIVED, frd-review A11]. Toko tutup SHALL tidak tampil dan tidak dapat di-checkout; pesanan berjalan tetap diproses.

#### Scenario: Toggle tutup
- **WHEN** penjual menutup toko lewat `PUT /seller/store/open`
- **THEN** status efektif menjadi tutup dalam ≤ 30 dtk (TTL `store:{id}:open`, dihapus aktif) dan kartu toko menampilkan "Tutup"
- **E2E**: store-onboarding-kyc-C05 (playwright; web)

#### Scenario: Jam operasional tumpang tindih
- **WHEN** penjual mengirim dua rentang jam yang tumpang tindih pada hari yang sama
- **THEN** sistem menolak dengan 400 `VALIDATION_ERROR` "Jam operasional tidak boleh tumpang tindih." dan jam lama tetap
- **E2E**: store-onboarding-kyc-E02 (playwright; api)

#### Scenario: Auto-tutup setelah pesanan terlewat
- **WHEN** dua pesanan berturut-turut berstatus `AUTO_CANCELLED` karena timeout penjual
- **THEN** `is_open_manual` menjadi false dan penjual melihat peringatan "Toko ditutup otomatis karena pesanan terlewat."
- **E2E**: store-onboarding-kyc-E03 (playwright; api)

### Requirement: Ongkir, minimum order, estimasi siap
**FRD**: SEL-STO-03
Sistem SHALL menyimpan `fee_mode` (`FREE`, `FLAT`, `TIERED`), `fee_flat`, `fee_tiers`, `min_order_amount`, `est_prep_minutes`, dan memvalidasi: `TIERED` wajib `fee_tiers` berurutan naik pada `up_to_m` dengan `fee ≥ 0`, nilai uang bilangan bulat Rupiah.

#### Scenario: Ongkir bertingkat valid
- **WHEN** penjual menyimpan tier `[{up_to_m:1000,fee:0},{up_to_m:3000,fee:5000}]`
- **THEN** `PUT /seller/store/delivery-fee` sukses dan tier tersimpan berurutan
- **E2E**: store-onboarding-kyc-C06 (playwright; web)

#### Scenario: Tier tidak valid
- **WHEN** penjual mengirim `TIERED` tanpa `fee_tiers` atau dengan `up_to_m` tidak naik
- **THEN** sistem menolak dengan 400 `VALIDATION_ERROR` "Tarif ongkir bertingkat tidak valid." dan tidak mengubah data
- **E2E**: store-onboarding-kyc-N06 (playwright; api)

### Requirement: Ongkir dihitung server dari jarak toko ke titik antar
**FRD**: G3
Sistem SHALL menjadikan ongkir dan minimum order sebagai aturan toko yang dihitung server (klien tidak mengirim ongkir) sehingga penjual tidak rugi mengantar jauh; fungsi `compute_delivery_fee` dimiliki `discovery-radius`, dan skema serta validasi aturan dimiliki change ini.

#### Scenario: Klien mengirim ongkir sendiri
- **WHEN** klien menyertakan field `delivery_fee` pada body checkout atau pengaturan
- **THEN** sistem menolak dengan 400 `VALIDATION_ERROR` "Field tidak dikenal." (`deny_unknown_fields`) dan tidak mengubah data
- **E2E**: store-onboarding-kyc-M02 (playwright; api)

### Requirement: Ubah lokasi toko dengan re-approval
**FRD**: SEL-STO-04
Sistem SHALL menyimpan lokasi baru di `pending_location` dan menunggu approval admin, membatasi maksimal 1 perubahan per `store_location_change_cooldown_days` hari (30) [DERIVED], mewajibkan GPS asli (bukan mock), dan mengirim perubahan profil (foto, deskripsi, kontak) ke moderasi ringan.

#### Scenario: Ajukan lokasi baru
- **WHEN** penjual mengirim `PUT /seller/store/location` dengan GPS asli dan titik dalam area layanan
- **THEN** `pending_location` terisi, `location` lama tetap dipakai discovery, dan status permintaan "Menunggu persetujuan"
- **E2E**: store-onboarding-kyc-C07 (playwright; web)

#### Scenario: Perubahan kedua dalam 30 hari
- **WHEN** penjual mengajukan lokasi lagi sebelum cooldown berakhir
- **THEN** sistem menolak dengan 409 `LOCATION_CHANGE_COOLDOWN` "Lokasi toko hanya dapat diubah sekali dalam 30 hari." [DERIVED] dan `pending_location` tidak berubah
- **E2E**: store-onboarding-kyc-N07 (playwright; api)

### Requirement: Penerima notifikasi WA
**FRD**: SEL-STO-05
Sistem SHALL menjadikan nomor terdaftar sebagai penerima default dan mengizinkan maksimal 2 nomor staf tambahan yang diverifikasi OTP (`ADD_STAFF_PHONE`).

#### Scenario: Tambah nomor staf ketiga
- **WHEN** penjual yang sudah punya 2 nomor staf menambah nomor ketiga
- **THEN** sistem menolak dengan 409 `ALREADY_EXISTS` "Maksimal 2 nomor tambahan." [DERIVED code] dan daftar tidak berubah
- **E2E**: store-onboarding-kyc-E04 (playwright; api)

### Requirement: Heartbeat penjual dan badge offline
**FRD**: §3.8
Sistem SHALL menerima `POST /seller/heartbeat` tiap 60 dtk saat app aktif (kunci Redis `seller:seen:{store_id}`, tulis ke DB tiap 5 menit) dan menandai toko "kemungkinan offline" bila status buka tetapi tanpa heartbeat lebih dari `seller_offline_after_min` menit [DERIVED, A10], menampilkan badge dan peringatan checkout.

#### Scenario: Toko buka tanpa heartbeat
- **WHEN** toko berstatus buka dan heartbeat terakhir lebih lama dari `seller_offline_after_min`
- **THEN** kartu toko menampilkan badge "Kemungkinan offline"
- **E2E**: store-onboarding-kyc-E05 (playwright; api)
