# DoD mobile-auth-ui-polish (2026-12-12)

## Gate 0
- Keputusan pemilik dan turunan tercatat di design.md. Open questions: tidak ada.

## Status
- Diimplementasikan di `mobile-buyer` dan `mobile-seller`: komponen auth bersama (`AuthShell`, `AuthTextField` dengan lihat password, `AuthOtpField`, `AuthStepBadge`, spanduk galat, `DdkLogoMark`), Masuk, Daftar, OTP, Lupa password kedua app, Landing penjual baru, dan layar Daftar plus OTP penjual (sebelumnya tidak ada: `/register` tanpa rute). Bukti per tugas ada di tasks.md.
- Flutter: `flutter analyze` bersih; buyer 181 dan seller 151 tes lulus (baru: `test/features/auth/auth_ui_polish_test.dart` di kedua app, tes repository registrasi penjual).
- Maestro (emulator `daridanke_api35`, APK dev baru): `scripts/e2e-auth-ui-polish.sh all` (C05 C01 C06 C02) lulus dua putaran; regresi lulus: buyer-profile 8/8, discovery, checkout, disputes, orders C03, workspace, ui-polish 6/6, maps, auth-rbac C06 dan C07, store-onboarding C02, catalog C02, gps C07, scaffold smoke, seller-landing C06.
- Tangkapan layar emulator diperiksa: landing, login, daftar dengan galat per kolom, lupa password penjual; login pembeli.

## Perubahan perilaku dan catatan
- Penjual baru sekarang dapat mendaftar dari aplikasi (akun lalu wizard toko). Tombol "Daftar jadi penjual" membuka layar Daftar, bukan Masuk.
- Flow Maestro lama disesuaikan, bukan perilaku aplikasi: `hideKeyboard` dihapus (23 baris di 19 flow) karena pada emulator ini perintah itu menekan Back saat IME tidak tampil, dan Back di tab Profil sekarang kembali ke Beranda; flow checkout C01 dan C02 memakai `scrollUntilVisible` karena produk berada di bawah daftar toko sejak mobile-ui-polish.
- Batas OTP per IP (10/jam) tetap berlaku: kosongkan Redis db 5 atau restart backend E2E bila flow terkena `RATE_LIMITED`; discovery dan checkout memerlukan DB E2E bersih karena toko dari flow pesanan berjarak 0,0 km menutupi hasil.
- Terbuka: wizard toko (langkah 3-4) hanya mewarisi tema baru; tema gelap penjual belum ada di v1.
