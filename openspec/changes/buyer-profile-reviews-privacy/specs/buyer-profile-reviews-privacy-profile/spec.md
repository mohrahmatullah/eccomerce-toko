## ADDED Requirements

### Requirement: Profil dan pengaturan notifikasi pembeli
Sistem SHALL mengizinkan pembeli mengubah nama (2–60 karakter tanpa karakter kontrol), mengatur `wa_notify`, dan mendaftarkan token FCM lewat `PUT /buyer/devices/fcm`, dengan teks id-ID dan hanya untuk data miliknya sendiri.
**FRD**: BUY-PRF

#### Scenario: Ubah nama
- **WHEN** pembeli mengubah nama di layar Profil dan menekan `profile_save`
- **THEN** nama baru tampil dan tersimpan
- **E2E**: buyer-profile-reviews-privacy-C01 (maestro; android)

#### Scenario: Aktifkan notifikasi WA
- **WHEN** pembeli menyalakan `profile_notif_wa_toggle`
- **THEN** `buyer_profiles.wa_notify` menjadi true dan token FCM perangkat terdaftar
- **E2E**: buyer-profile-reviews-privacy-C02 (maestro; android)

#### Scenario: Nama tidak valid
- **WHEN** pembeli memanggil `PUT /buyer/profile` dengan nama 1 karakter
- **THEN** sistem menolak dengan 400 `VALIDATION_ERROR` "Input tidak valid." dan nama tidak berubah
- **E2E**: buyer-profile-reviews-privacy-N06 (playwright; api)

### Requirement: Pusat bantuan, tema, dan versi aplikasi
Sistem SHALL menyediakan di APK Pembeli layar Bantuan (FAQ dan kontak DPO dari `dpo_contact`), pilihan tema terang/gelap/sistem yang disimpan lokal, dan tampilan versi aplikasi.
**FRD**: BUY-PRF (bantuan, tema, versi), §7.6 (kontak DPO di app)

#### Scenario: Kontak DPO tampil
- **WHEN** pembeli membuka Bantuan
- **THEN** `help_dpo_contact` menampilkan kontak dari konfigurasi
- **E2E**: buyer-profile-reviews-privacy-C09 (maestro; android)

#### Scenario: Tema gelap bertahan
- **WHEN** pembeli memilih `profile_theme_dark` lalu menutup dan membuka ulang app
- **THEN** tampilan tetap gelap
- **E2E**: buyer-profile-reviews-privacy-E07 (maestro; android)

### Requirement: Force-update di kedua APK
Sistem SHALL menjawab `426 APP_UPGRADE_REQUIRED` "Perbarui aplikasi untuk melanjutkan." bila `X-App-Version` di bawah `min_app_version.buyer` atau `min_app_version.seller`, dan kedua APK SHALL menampilkan layar force-update non-dismissible; versi sama dengan minimum SHALL diizinkan.
**FRD**: BUY-PRF (force-update), §4.0 `min_app_version.*`, §6.1

#### Scenario: APK Pembeli versi lama
- **WHEN** APK Pembeli berversi di bawah minimum membuka app
- **THEN** `force_update_screen` tampil dan tidak ada fitur yang dapat diakses
- **E2E**: buyer-profile-reviews-privacy-C06 (maestro; android)

#### Scenario: APK Penjual versi lama
- **WHEN** APK Penjual berversi di bawah minimum membuka app
- **THEN** `force_update_screen` tampil dan tidak ada fitur yang dapat diakses
- **E2E**: buyer-profile-reviews-privacy-C07 (maestro; android)

#### Scenario: Versi sama dengan minimum
- **WHEN** klien mengirim `X-App-Version` sama dengan minimum
- **THEN** permintaan diproses normal
- **E2E**: buyer-profile-reviews-privacy-E04 (playwright; api)

#### Scenario: Header versi lama dipalsukan
- **WHEN** klien mengirim `X-App-Version` di bawah minimum pada endpoint apa pun
- **THEN** sistem menolak dengan 426 `APP_UPGRADE_REQUIRED` dan tidak mengubah apa pun
- **E2E**: buyer-profile-reviews-privacy-M04 (playwright; api)
