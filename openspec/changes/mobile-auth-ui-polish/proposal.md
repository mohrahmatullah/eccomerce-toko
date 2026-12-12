## Why
Layar sebelum login di kedua APK masih polos: kerangka `AuthScaffold` hanya judul dan satu kartu, kolom isian tanpa tombol lihat password, galat berupa teks merah biasa, dan layar OTP berupa kolom teks biasa. Di APK Penjual, tombol "Daftar akun baru" mengarah ke `/register` yang tidak punya rute (pengguna kembali ke landing) dan CTA "Daftar jadi penjual" membuka layar login; layar registrasi penjual belum ada di aplikasi (SEL-AUTH-01 langkah 1-2). Pemilik meminta login dan register seller dan buyer diperbaiki dan seluruh tata letak kedua APK dirapikan (2026-12-12). FRD: BUY-AUTH-01, BUY-AUTH-02, BUY-AUTH-03, SEL-AUTH-01 (langkah akun), SEL-AUTH-02, SEL-AUTH-04.

## What Changes
- Komponen auth bersama (kedua app): `AuthShell` bermerek (logo, nama app, judul, kartu form, lebar maksimum 640, dapat digulir saat keyboard muncul), `AuthTextField` dengan tombol lihat/sembunyikan password, helper dan galat per kolom, `AuthErrorBanner` (ikon + teks, `liveRegion`), `AuthOtpField` (6 digit, angka saja), `AuthStepBadge` (Langkah n dari m), `DdkLogoMark` (CustomPaint dari `daridanke-mark.svg`, tanpa aset baru).
- Pembeli: Masuk, Daftar, Verifikasi OTP, Lupa password memakai komponen baru, validasi per kolom terlihat saat diisi, hitung mundur kirim ulang sebagai pil.
- Penjual: Landing bermerek (hero, tiga keunggulan, CTA), Masuk, Lupa password, dan layar Daftar baru (data akun lalu OTP) yang memakai `POST /auth/seller/otp/request` dan `/auth/seller/register`; setelah daftar, penjual masuk dan dialihkan ke wizard toko yang sudah ada.
- Layar lain di kedua app (form produk, onboarding, sesi, sengketa, checkout, detail pesanan, notifikasi, strike) memakai kerangka dalam-app yang dirapikan (`AuthScaffold` memakai tema baru, tanpa border manual) dan `DdkPage`.
- Mockup `design-system/daridanke/mockups.html`: figur revisi untuk Landing penjual, Masuk, Daftar, OTP, serta Masuk pembeli dan Daftar pembeli.

## Non-goals
- Mengubah kontrak API, aturan validasi server, atau alur OTP; semua `Semantics(identifier:)` yang dipakai Maestro dan tes tetap.
- Package, font, atau warna baru di luar `tokens.json`; tema gelap penjual.
- Wizard toko (SEL-AUTH-01 langkah 3-4) tidak berubah perilakunya; hanya tampilan lewat tema dan kerangka bersama.

## Impact
- Pages per role: BUYER: login, register, otp, forgot; SELLER: landing, login, register (baru), otp register (baru), forgot, kerangka dalam-app.
- APIs / events / data: tidak ada perubahan; penjual memanggil endpoint `/auth/seller/otp/request` (purpose `REGISTER`) dan `/auth/seller/register` yang sudah ada di `openapi.json`.
- Modules called: auth-rbac-isolation, store-onboarding-kyc, seller-landing-dashboard, mobile-ui-polish.
- Platforms: android; screens per role: BUYER 4, SELLER 5 baru atau berubah.
- E2E scenarios: tes widget Dart (tata letak, validasi, skala teks) dan Maestro android (login, daftar, OTP).

## Risks
- Route `/register` dan `/register/otp` penjual baru harus masuk `_publicRoutes`; rancangan guard diuji agar pengguna tanpa draf tidak mendarat di OTP.
- `AuthScaffold` dipakai juga oleh layar dalam-app (Toko, onboarding, form produk); perubahan dibatasi pada gaya, bukan struktur, dan suite lama menjadi regresi.
- Password penjual disimpan di memori draf saja (seperti pembeli), tidak ke disk.
