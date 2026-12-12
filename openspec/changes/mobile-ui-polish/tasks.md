## 0. Gate 0
- [ ] 0.1 Keputusan di design.md lengkap (navigasi bawah, tanpa package, light-first)

## 1. Tema dan komponen bersama (kedua app)
- [ ] 1.1 TEST `buildAppTheme` memuat appBar/card/input/button/chip/navigationBar dari token dan kontras AA tetap lulus: gagal, lalu implementasi
- [ ] 1.2 TEST `DdkPage` membatasi lebar 640 dan tidak overflow pada 320x568 skala 1,3; `DdkStatCard`, `DdkActionTile` (identifier, sasaran 48), `DdkStatusPill`, `DdkEmptyState`

## 2. Penjual
- [ ] 2.1 TEST Beranda penjual: data, kosong, galat dashboard, kartu pesanan baru hanya bila ada (C01, E01, N01, C03)
- [ ] 2.2 TEST navigasi bawah via `ShellRoute` dan Back dari tab ke Beranda (C04, C05)
- [ ] 2.3 Rapikan layar lain penjual memakai komponen bersama (Pesanan, Produk, Toko, Dashboard, Notifikasi, Sengketa, Strike, Sesi, Auth, Onboarding) tanpa mengubah identifier
- [ ] 2.4 TEST ukuran kecil, teks besar, tablet untuk layar utama (C06)

## 3. Pembeli
- [ ] 3.1 TEST Beranda pembeli dirapikan, Keluar pindah ke Profil (C02, C07)
- [ ] 3.2 TEST navigasi bawah dan Keranjang offline (C08, E02)
- [ ] 3.3 Rapikan layar lain pembeli (Keranjang, Checkout, Pesanan, Detail, PIN, Sengketa, Ulasan, Profil, Bantuan, Auth) tanpa mengubah identifier
- [ ] 3.4 TEST ukuran kecil, teks besar, tablet untuk layar utama (C09)

## 4. E2E dan verifikasi
- [ ] 4.1 Alur Maestro `.maestro/flows/mobile-ui-polish/*.yaml` (C01 C02 C03 C04 C07 C08) dan runner `scripts/e2e-ui-polish.sh`; flow lama (maps, orders, buyer-profile, workspace) lulus sebagai regresi; dua putaran berturut-turut
- [ ] 4.2 `flutter analyze` dan `flutter test` kedua app; tangkapan layar emulator Beranda penjual dan pembeli diperiksa
- [ ] 4.3 `openspec validate --all --strict`, `scripts/check-traceability.sh`, `scripts/check-test-inventory.sh`
- [ ] 4.4 Perbarui `frd-traceability.md` (SEL-ORD-01, SEL-STO-01, BUY-DISC-01) dan `dod.md` dengan bukti
