## 0. Gate 0
- [x] 0.1 Keputusan di design.md lengkap (registrasi penjual dua tahap, logo CustomPaint, tombol lihat password)
  - Verified 2026-12-12 on working tree of feature/mobile-auth-ui-polish (commit hash in PR): design.md: keputusan turunan tercatat; Open questions tidak ada

## 1. Komponen auth bersama (kedua app)
- [x] 1.1 TEST `AuthShell`, `AuthTextField` (lihat password, galat), `AuthErrorBanner`, `AuthOtpField`, `AuthStepBadge`, `DdkLogoMark` (identifier, 320x568 skala 1,3): gagal, lalu implementasi
  - Verified 2026-12-12 on working tree of feature/mobile-auth-ui-polish (commit hash in PR): auth_ui_polish_test (buyer 8 tes, seller 8 tes): merek, tombol lihat password, spanduk galat, lencana langkah, 320x568 skala 1,3 dan tablet; analyze bersih

## 2. Pembeli
- [x] 2.1 TEST Masuk, galat server, tombol lihat password (C01, E01)
  - Verified 2026-12-12 on working tree of feature/mobile-auth-ui-polish (commit hash in PR): buyer auth_ui_polish_test C01 (lihat password), E01 (galat server, isian tetap) lulus; Maestro mobile-auth-ui-polish-C05 2x lulus
- [x] 2.2 TEST Daftar valid/tidak valid dan OTP dengan hitung mundur (C02, E02, N01)
  - Verified 2026-12-12 on working tree of feature/mobile-auth-ui-polish (commit hash in PR): buyer auth_ui_polish_test E02, N01, C02 lulus; Maestro mobile-auth-ui-polish-C06 2x lulus
- [x] 2.3 TEST Lupa password (C03) dan responsif 320 dan tablet (C04)
  - Verified 2026-12-12 on working tree of feature/mobile-auth-ui-polish (commit hash in PR): buyer auth_ui_polish_test C03 dan C04 (320x568 skala 1,3 dan tablet 800x1280 tanpa overflow, kartu maks 640) lulus

## 3. Penjual
- [x] 3.1 TEST Landing, Masuk, galat server (C01, E01)
  - Verified 2026-12-12 on working tree of feature/mobile-auth-ui-polish (commit hash in PR): seller auth_ui_polish_test C01, E01 lulus; landing_test lama lulus; Maestro mobile-auth-ui-polish-C01 2x lulus
- [x] 3.2 TEST repository `requestRegisterOtp` dan `register`, layar Daftar dan OTP, rute publik dan guard draf (C02, E02, N01)
  - Verified 2026-12-12 on working tree of feature/mobile-auth-ui-polish (commit hash in PR): seller auth_repository_test (OTP REGISTER dan /auth/seller/register), auth_ui_polish_test E02, N01, C02 lulus; Maestro mobile-auth-ui-polish-C02 2x lulus (landing, daftar, OTP, seller_home)
- [x] 3.3 TEST Lupa password (C03) dan responsif 320 dan tablet (C04)
  - Verified 2026-12-12 on working tree of feature/mobile-auth-ui-polish (commit hash in PR): seller auth_ui_polish_test C03 dan C04 (landing, login, register, OTP, forgot) lulus

## 4. Layar lain
- [x] 4.1 Rapikan `AuthScaffold` dalam-app (Toko, onboarding, form produk) tanpa mengubah identifier; suite lama sebagai regresi
  - Verified 2026-12-12 on working tree of feature/mobile-auth-ui-polish (commit hash in PR): AuthScaffold dalam-app dirapikan (tanpa border manual); seller 151 dan buyer 181 tes lulus; regresi Maestro: buyer-profile 8/8, discovery, checkout, disputes, orders C03, workspace, ui-polish 6/6, maps, auth-rbac C06 dan C07, store-onboarding C02, catalog C02, gps C07, scaffold smoke, seller-landing C06

## 5. E2E dan verifikasi
- [x] 5.1 Maestro `.maestro/flows/mobile-auth-ui-polish/*.yaml` (buyer C01 C02, seller C01 C02) dan runner `scripts/e2e-auth-ui-polish.sh`; flow auth, mobile-ui-polish, workspace lama lulus sebagai regresi; dua putaran berturut-turut
  - Verified 2026-12-12 on working tree of feature/mobile-auth-ui-polish (commit hash in PR): scripts/e2e-auth-ui-polish.sh all: C05 C01 C06 C02 lulus dua putaran berturut-turut; regresi seperti 4.1. Flow lama disesuaikan: hideKeyboard dihapus (menekan Back saat IME tidak tampil), checkout C01/C02 memakai scrollUntilVisible karena produk kini di bawah daftar toko
- [x] 5.2 `flutter analyze` dan `flutter test` kedua app; tangkapan layar emulator semua layar auth diperiksa
  - Verified 2026-12-12 on working tree of feature/mobile-auth-ui-polish (commit hash in PR): flutter analyze bersih; buyer 181 dan seller 151 tes lulus; tangkapan layar emulator landing, login, daftar (galat per kolom), forgot penjual dan login pembeli diperiksa
- [x] 5.3 `openspec validate --all --strict`, `scripts/check-traceability.sh`, `scripts/check-test-inventory.sh`
  - Verified 2026-12-12 on working tree of feature/mobile-auth-ui-polish (commit hash in PR): validate --all --strict, check-traceability.sh, check-test-inventory.sh lulus (lihat dod.md)
- [x] 5.4 Mockup `mockups.html` direvisi; `frd-traceability.md` (BUY-AUTH-01/02/03, SEL-AUTH-01/02/04) dan `dod.md` diperbarui dengan bukti
  - Verified 2026-12-12 on working tree of feature/mobile-auth-ui-polish (commit hash in PR): mockups.html: figur A0, A0b, B0, B0b, B0c, B0d dirender dengan Playwright dan diperiksa; frd-traceability.md dan dod.md diperbarui
