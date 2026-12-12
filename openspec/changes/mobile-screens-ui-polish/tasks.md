## 0. Gate 0
- [x] 0.1 Reproduksi alur toko di emulator dan akar masalah tercatat di design.md
  - Verified 2026-12-12 on working tree of feature/mobile-screens-ui-polish (commit hash in PR): Maestro ad hoc: kartu toko membuka halaman toko, tetapi produk di halaman toko tidak dapat diketuk (onTap kosong); detail produk polos

## 1. Halaman toko, detail produk, keranjang (pembeli)
- [x] 1.1 TEST halaman toko: produk membuka detail, kosong, tutup, galat dan coba lagi, ulasan gagal, pesan server, 320x568 skala 1,3 dan tablet (C01, C02, C03, N01, N02, E01, E02, E03)
  - Verified 2026-12-12 on working tree of feature/mobile-screens-ui-polish (commit hash in PR): store_page_test.dart 9 tes lulus; discovery_test.dart dan test/features/cart lulus; flutter analyze bersih
- [x] 1.2 Implementasi halaman toko, detail produk, keranjang, DdkErrorState, DdkLoadingList, DdkNotice
  - Verified 2026-12-12 on working tree of feature/mobile-screens-ui-polish (commit hash in PR): analyze bersih; tangkapan layar emulator detail produk diperiksa
- [x] 1.3 Maestro mobile-screens-ui-polish-C01 (kartu toko, produk, detail, Back)
  - Verified 2026-12-12 on working tree of feature/mobile-screens-ui-polish (commit hash in PR): scripts/e2e-screens-ui-polish.sh all lulus 2x berturut-turut (APK dev baru)

## 2. Mockup dan layar pembeli lain
- [x] 2.1 Mockup mockups.html: figur S1, S1b, S1c, S1d (halaman toko), S2 (detail produk), S3 (keranjang)
  - Verified 2026-12-12 on working tree of feature/mobile-screens-ui-polish-buyer (commit hash in PR): dirender dengan Playwright dan diperiksa visual (6 figur tampil tanpa overflow)
- [x] 2.2 TEST lalu implementasi: checkout, status pesanan menunggu, detail pesanan, PIN serah-terima, daftar dan detail sengketa (C04, N03, E04)
  - Verified 2026-12-12 on working tree of feature/mobile-screens-ui-polish-buyer (commit hash in PR): buyer_screens_polish_test 6 tes lulus (320x568 skala 1,3 dan tablet; menemukan overflow nyata di status pesanan yang diperbaiki dengan ListView); test/features/cart, orders, disputes lulus; flutter analyze lib dan test bersih
  - Verified 2026-12-12 on working tree of feature/mobile-screens-ui-polish-buyer (commit hash in PR): Maestro lama yang menyentuh layar ini lulus: cart-checkout-cod C01 dan C02, orders (seluruh runner), disputes-refunds C02 C03 N06 E07; flow checkout C02 dan disputes C02 dan N06 disesuaikan (pressKey Enter dan scrollUntilVisible karena keyboard menutup tombol)

## 3. Layar penjual
- [x] 3.1 Mockup S4-S7 (detail pesanan, serah-terima, strike, notifikasi) di mockups.html
  - Verified 2026-12-12 on working tree of feature/mobile-screens-ui-polish-seller (commit hash in PR): dirender dengan Playwright dan diperiksa visual
- [x] 3.2 TEST lalu implementasi: notifikasi, strike, dashboard, detail pesanan, serah-terima, daftar dan detail sengketa, sesi (C05-C09)
  - Verified 2026-12-12 on working tree of feature/mobile-screens-ui-polish-seller (commit hash in PR): screens_polish_test 10 tes lulus (320x568 skala 1,3 dan tablet; menemukan overflow nyata di kartu notifikasi, diperbaiki dengan aksi di baris bawah); tes lama dashboard, notifications, strikes, orders, disputes lulus; flutter analyze lib dan test bersih
  - Verified 2026-12-12 on working tree of feature/mobile-screens-ui-polish-seller (commit hash in PR): Maestro lama yang menyentuh layar ini lulus: runner orders (seluruh), fraud C06 dan C06E, workspace C07 (dashboard), disputes (seluruh); flow fraud C06-empty disesuaikan ke regex karena teks keadaan kosong kini digabung dengan teks bantuan dalam satu simpul semantik

## 4. Sisa layar pembeli dan penjual
- [x] 4.1 Mockup S8-S11 (ulasan, profil, form komplain, toko saya) di mockups.html
  - Verified 2026-12-12 on working tree of feature/mobile-screens-ui-polish-rest (commit hash in PR): dirender dengan Playwright dan diperiksa visual
- [x] 4.2 TEST lalu implementasi pembeli: ulasan, profil, bantuan, form komplain, sheet filter, notifikasi peta (C10, C11, C12)
  - Verified 2026-12-12 on working tree of feature/mobile-screens-ui-polish-rest (commit hash in PR): rest_screens_polish_test 6 tes lulus (320x568 skala 1,3 dan tablet; menemukan overflow nyata di sheet filter pada 320, diperbaiki dengan dropdown isExpanded); tes lama profile, reviews, discovery, disputes lulus; analyze bersih
- [x] 4.3 TEST lalu implementasi penjual: Toko saya dan wizard pendaftaran toko (C13)
  - Verified 2026-12-12 on working tree of feature/mobile-screens-ui-polish-rest (commit hash in PR): screens_polish_test 12 tes lulus; tes lama onboarding dan home lulus; analyze bersih
- [x] 4.4 Maestro lama yang menyentuh layar ini
  - Verified 2026-12-12 on working tree of feature/mobile-screens-ui-polish-rest (commit hash in PR): lulus: buyer-profile 8/8 (profil, bantuan, ulasan), reviews, disputes, maps C01 C02 C03 E01 C07 C10, store-onboarding-kyc C02 (wizard); maps C08 dan C09 gagal karena kartu Toko saya bertambah tinggi (pita offline dan pil status) sehingga tombol Ajukan lokasi baru turun di bawah layar, flow disesuaikan dengan swipe di area non-peta lalu lulus
