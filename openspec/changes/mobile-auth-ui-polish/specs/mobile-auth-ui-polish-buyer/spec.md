## ADDED Requirements

### Requirement: Masuk pembeli bermerek
Sistem SHALL menampilkan layar Masuk pembeli dengan logo, judul, kolom Nomor WhatsApp dan Password dengan tombol lihat password, galat server di spanduk dekat form, dan tombol Masuk nonaktif saat memuat atau offline; identifier lama dipertahankan.
**FRD**: BUY-AUTH-02

#### Scenario: Masuk pembeli
- **WHEN** pembeli mengisi akun, mengetuk lihat password lalu Masuk
- **THEN** password tampil sebagai teks lalu beranda pembeli tampil
- **E2E**: mobile-auth-ui-polish-C05 (maestro; android)

#### Scenario: Masuk gagal
- **WHEN** server menolak kredensial
- **THEN** spanduk galat berisi pesan server tampil dan kolom tetap terisi
- **E2E**: mobile-auth-ui-polish-E03 (flutter widget test; android)

### Requirement: Registrasi pembeli rapi
Sistem SHALL menampilkan layar Daftar dengan lencana Langkah 1 dari 2, petunjuk per kolom saat isian tidak valid, dan tombol Kirim kode OTP nonaktif sampai nama, nomor, password, dan persetujuan syarat valid, lalu layar OTP dengan kolom 6 digit dan kirim ulang berhitung mundur.
**FRD**: BUY-AUTH-01

#### Scenario: Daftar pembeli berhasil
- **WHEN** pembeli baru mengisi data valid dan OTP benar
- **THEN** beranda pembeli tampil
- **E2E**: mobile-auth-ui-polish-C06 (maestro; android)

#### Scenario: Data belum valid
- **WHEN** nomor tidak berformat 08xx atau password kurang dari 8 karakter
- **THEN** tombol nonaktif dan petunjuk tampil di bawah kolom yang salah
- **E2E**: mobile-auth-ui-polish-E04 (flutter widget test; android)

#### Scenario: Kirim ulang OTP
- **WHEN** layar OTP tampil
- **THEN** tombol Kirim ulang nonaktif dengan hitung mundur lalu aktif
- **E2E**: mobile-auth-ui-polish-N02 (flutter widget test; android)

### Requirement: Lupa password pembeli rapi
Sistem SHALL menampilkan Lupa password pembeli dalam kerangka yang sama dengan Masuk dan identifier lama.
**FRD**: BUY-AUTH-03

#### Scenario: Lupa password
- **WHEN** pembeli meminta kode reset
- **THEN** kolom OTP dan password baru tampil dan nomor terkunci
- **E2E**: mobile-auth-ui-polish-C07 (flutter widget test; android)

### Requirement: Tata letak auth pembeli responsif
Sistem SHALL memuat layar Masuk, Daftar, OTP, dan Lupa password pembeli tanpa overflow pada 320x568 dengan skala teks 1,3 dan pada tablet dengan konten maksimum 640, serta dapat digulir saat keyboard tampil.
**FRD**: BUY-AUTH-02

#### Scenario: Layar kecil dan teks besar
- **WHEN** layar-layar tersebut dirender pada 320x568 dengan skala teks 1,3
- **THEN** tidak ada galat tata letak
- **E2E**: mobile-auth-ui-polish-C08 (flutter widget test; android)
