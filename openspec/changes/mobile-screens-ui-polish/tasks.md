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

## 3. Sisa (belum dikerjakan)
- [ ] 3.1 Layar pembeli: form sengketa, ulasan, bantuan, profil, filter, peta
- [ ] 3.2 Layar penjual: dashboard, notifikasi, detail pesanan, serah-terima, form produk, stok, sengketa, strike, sesi, wizard toko, pengaturan toko
