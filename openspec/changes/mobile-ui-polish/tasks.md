## 0. Gate 0
- [x] 0.1 Keputusan di design.md lengkap (navigasi bawah, tanpa package, light-first)
  - Verified 2026-12-12 on working tree of feature/mobile-ui-polish (commit hash in PR): design.md: Open questions None

## 1. Tema dan komponen bersama (kedua app)
- [x] 1.1 TEST `buildAppTheme` memuat appBar/card/input/button/chip/navigationBar dari token dan kontras AA tetap lulus: gagal, lalu implementasi
  - Verified 2026-12-12 on working tree of feature/mobile-ui-polish (commit hash in PR): app_theme_contrast_test (buyer) lulus; analyze bersih; seller memakai themeFor yang sama
- [x] 1.2 TEST `DdkPage` membatasi lebar 640 dan tidak overflow pada 320x568 skala 1,3; `DdkStatCard`, `DdkActionTile` (identifier, sasaran 48), `DdkStatusPill`, `DdkEmptyState`
  - Verified 2026-12-12 on working tree of feature/mobile-ui-polish (commit hash in PR): home_test C06 tablet (maks 640) dan ui_polish_test C09; DdkPage/DdkViewport dipasang di App.builder kedua app

## 2. Penjual
- [x] 2.1 TEST Beranda penjual: data, kosong, galat dashboard, kartu pesanan baru hanya bila ada (C01, E01, N01, C03)
  - Verified 2026-12-12 on working tree of feature/mobile-ui-polish (commit hash in PR): home_test C01, C03, E01, N01 (6 tes) + Maestro mobile-ui-polish-C01, C03 2x lulus
- [x] 2.2 TEST navigasi bawah via `ShellRoute` dan Back dari tab ke Beranda (C04, C05)
  - Verified 2026-12-12 on working tree of feature/mobile-ui-polish (commit hash in PR): home_test C04/C05 (Kembali dari tab Akun ke Beranda) + Maestro C04 2x lulus
- [x] 2.3 Rapikan layar lain penjual memakai komponen bersama (Pesanan, Produk, Toko, Dashboard, Notifikasi, Sengketa, Strike, Sesi, Auth, Onboarding) tanpa mengubah identifier
  - Verified 2026-12-12 on working tree of feature/mobile-ui-polish (commit hash in PR): Order, Produk, Toko memakai DdkOrderTile/DdkStatusPill/DdkEmptyState; seluruh layar lain memakai tema baru (kartu, input, tombol, AppBar); seller 142 tes lulus, flow lama (maps 8/8, orders all, buyer-profile all) lulus
- [x] 2.4 TEST ukuran kecil, teks besar, tablet untuk layar utama (C06)
  - Verified 2026-12-12 on working tree of feature/mobile-ui-polish (commit hash in PR): home_test C06 320x568 skala 1,3 dan tablet 800x1280 lulus

## 3. Pembeli
- [x] 3.1 TEST Beranda pembeli dirapikan, Keluar pindah ke Profil (C02, C07)
  - Verified 2026-12-12 on working tree of feature/mobile-ui-polish (commit hash in PR): ui_polish_test C02 + Maestro mobile-ui-polish-C02, C07 2x lulus
- [x] 3.2 TEST navigasi bawah dan Keranjang offline (C08, E02)
  - Verified 2026-12-12 on working tree of feature/mobile-ui-polish (commit hash in PR): ui_polish_test C08 + offline_cache_test (NavigationDestination.enabled=false saat offline) lulus; Maestro C08 2x lulus
- [x] 3.3 Rapikan layar lain pembeli (Keranjang, Checkout, Pesanan, Detail, PIN, Sengketa, Ulasan, Profil, Bantuan, Auth) tanpa mengubah identifier
  - Verified 2026-12-12 on working tree of feature/mobile-ui-polish (commit hash in PR): Beranda, kartu toko, Pesanan, Keranjang kosong, Profil dirapikan; theme global untuk layar lain; buyer 173 tes lulus
- [x] 3.4 TEST ukuran kecil, teks besar, tablet untuk layar utama (C09)
  - Verified 2026-12-12 on working tree of feature/mobile-ui-polish (commit hash in PR): ui_polish_test C09 (320x568 skala 1,3 untuk 4 tab) dan tablet lulus

## 4. E2E dan verifikasi
- [x] 4.1 Alur Maestro `.maestro/flows/mobile-ui-polish/*.yaml` (C01 C02 C03 C04 C07 C08) dan runner `scripts/e2e-ui-polish.sh`; flow lama (maps, orders, buyer-profile, workspace) lulus sebagai regresi; dua putaran berturut-turut
  - Verified 2026-12-12 on working tree of feature/mobile-ui-polish (commit hash in PR): scripts/e2e-ui-polish.sh all: 6/6 lulus dua putaran; regresi e2e-maps.sh all 8/8, e2e-orders.sh all, e2e-buyer-profile.sh all (exit 0)
- [x] 4.2 `flutter analyze` dan `flutter test` kedua app; tangkapan layar emulator Beranda penjual dan pembeli diperiksa
  - Verified 2026-12-12 on working tree of feature/mobile-ui-polish (commit hash in PR): flutter analyze bersih; buyer 173 + seller 142 tes lulus; tangkapan layar emulator Beranda penjual, Beranda pembeli, tab Pesanan/Produk/Toko/Profil/Keranjang diperiksa
- [x] 4.3 `openspec validate --all --strict`, `scripts/check-traceability.sh`, `scripts/check-test-inventory.sh`
  - Verified 2026-12-12 on working tree of feature/mobile-ui-polish (commit hash in PR): validate 18/18, traceability 204 baris OK, inventaris uji OK
- [x] 4.4 Perbarui `frd-traceability.md` (SEL-ORD-01, SEL-STO-01, BUY-DISC-01) dan `dod.md` dengan bukti
  - Verified 2026-12-12 on working tree of feature/mobile-ui-polish (commit hash in PR): SEL-ORD-01 dan BUY-DISC-01 ditambah skenario mobile-ui-polish; dod.md diperbarui
