## ADDED Requirements

### Requirement: Landing dan masuk penjual bermerek
Sistem SHALL menampilkan pada landing penjual logo, judul, tiga keunggulan, tombol Daftar dan Masuk, dan pada layar masuk kolom Nomor WhatsApp dan Password dengan tombol lihat password, galat server di spanduk dekat form, dan tombol Masuk nonaktif saat memuat atau offline; identifier lama dipertahankan.
**FRD**: SEL-AUTH-02

#### Scenario: Masuk penjual
- **WHEN** penjual membuka landing, mengetuk Masuk, mengisi akun, mengetuk lihat password lalu Masuk
- **THEN** password tampil sebagai teks lalu beranda penjual tampil
- **E2E**: mobile-auth-ui-polish-C01 (maestro; android)

#### Scenario: Masuk gagal
- **WHEN** server menolak kredensial
- **THEN** spanduk galat berisi pesan server tampil di atas tombol dan kolom tetap terisi
- **E2E**: mobile-auth-ui-polish-E01 (flutter widget test; android)

### Requirement: Registrasi penjual di aplikasi
Sistem SHALL menyediakan layar Daftar penjual (nama pemilik, nomor WhatsApp, password, persetujuan syarat) dan layar Verifikasi OTP dengan kirim ulang berhitung mundur, memakai endpoint registrasi penjual yang ada, lalu mengarahkan penjual baru ke wizard toko; tombol Kirim kode SHALL nonaktif sampai semua kolom valid.
**FRD**: SEL-AUTH-01

#### Scenario: Daftar penjual berhasil
- **WHEN** penjual baru mengisi data valid, memasukkan OTP benar
- **THEN** sesi dibuat dan layar awal penjual tampil
- **E2E**: mobile-auth-ui-polish-C02 (maestro; android)

#### Scenario: Data belum valid
- **WHEN** nama kurang dari 2 karakter atau password kurang dari 8 karakter atau syarat belum dicentang
- **THEN** tombol Kirim kode nonaktif dan petunjuk kolom yang salah tampil di bawah kolom itu
- **E2E**: mobile-auth-ui-polish-E02 (flutter widget test; android)

#### Scenario: Kirim ulang OTP
- **WHEN** layar OTP tampil
- **THEN** tombol Kirim ulang nonaktif dengan hitung mundur dari server lalu aktif
- **E2E**: mobile-auth-ui-polish-N01 (flutter widget test; android)

### Requirement: Lupa password penjual rapi
Sistem SHALL menampilkan alur Lupa password penjual dalam kerangka yang sama dengan Masuk, dengan petunjuk langkah dan identifier lama.
**FRD**: SEL-AUTH-04

#### Scenario: Lupa password
- **WHEN** penjual mengetuk Lupa password lalu meminta kode
- **THEN** kolom OTP dan password baru tampil dan nomor terkunci
- **E2E**: mobile-auth-ui-polish-C03 (flutter widget test; android)

### Requirement: Tata letak auth penjual responsif
Sistem SHALL memuat landing, masuk, daftar, OTP, dan lupa password penjual tanpa overflow pada 320x568 dengan skala teks 1,3 dan pada tablet dengan konten maksimum 640, serta tetap dapat digulir saat keyboard tampil.
**FRD**: SEL-AUTH-02

#### Scenario: Layar kecil dan teks besar
- **WHEN** layar-layar tersebut dirender pada 320x568 dengan skala teks 1,3
- **THEN** tidak ada galat tata letak dan tombol utama dapat dicapai dengan menggulir
- **E2E**: mobile-auth-ui-polish-C04 (flutter widget test; android)
