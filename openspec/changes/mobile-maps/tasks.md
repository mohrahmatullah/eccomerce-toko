## 0. Gate 0
- [x] 0.1 Gate 0 decisions complete in design.md
  - Verified 2026-12-12 on e33afc9: design.md: Open questions None
- [x] 0.2 Pemilik menyetujui pengunduhan package peta (`flutter_map` + `latlong2`, FRD §8) untuk kedua app
  - Verified 2026-12-12 on e33afc9: persetujuan pemilik di chat 2026-12-12
  - Disetujui pemilik 2026-12-12 ("boleh, unduh flutter_map dan latlong2"); flutter_map ^8.4.0 + latlong2 ^0.10.1
- [ ] 0.3 Sumber tile `staging`/`prod` berizin diisi pemilik (`MAP_TILE_URL`); OSM publik hanya untuk `dev` [VERIFY]

## 1. Backend
- [x] 1.1 TEST setting `store_map_precision_m` (default 100, rentang 50-1000) di migrasi baru pada DB bersih: gagal, lalu migrasi forward-only
  - Verified 2026-12-12 on e33afc9: foundation_seed + migrasi 0033 pada DB bersih: lulus
- [x] 1.2 TEST `map_point` dibulatkan ke kisi, deterministik, tidak memuat titik persis, hanya toko ACTIVE dalam radius (mobile-maps-C05, N01, N02): gagal, lalu implementasi di `services`/`dto` discovery
  - Verified 2026-12-12 on e33afc9: discovery_api.rs mobile_maps_c05_n01_n02 + 3 tes snap_to_grid + Playwright e2e/tests/mobile-maps/api.spec.ts C05/N01/N02 (2x): lulus
- [x] 1.3 TEST `delivery_point` pada detail pesanan penjual tidak ada sebelum ACCEPTED, 404 untuk toko lain (mobile-maps-C10, M01): gagal, lalu implementasi
  - Verified 2026-12-12 on e33afc9: order_lifecycle_api t2_accept (delivery_point tak ada sebelum ACCEPTED, ada sesudahnya) + Playwright M01 (2x): lulus
- [x] 1.4 Regenerasi `openapi/openapi.json` dan `gen_dart_api.py mobile-buyer mobile-seller` (tambah skema ke `MODELS`); `--check` bersih
  - Verified 2026-12-12 on e33afc9: respons bertipe json!, `git diff openapi/openapi.json` kosong setelah regenerasi: tidak ada skema berubah

## 2. Komponen peta bersama (setelah 0.2)
- [x] 2.1 TEST widget `DdkMap`: atribusi tampil, tombol pusatkan, galat tile menampilkan pesan, reduce-motion tanpa animasi kamera: gagal, lalu implementasi `core/map/` di kedua app
  - Verified 2026-12-12 on e33afc9: discovery_map_test (E02 tile gagal, tombol pusatkan, atribusi): lulus
- [x] 2.2 TEST pin bukan warna saja: buka = penuh + label "Buka", tutup = kosong + label "Tutup" (mobile-maps-C04): gagal, lalu `StorePin`
  - Verified 2026-12-12 on e33afc9: discovery_map_test C04: lulus
- [ ] 2.3 (DITUNDA, belum ada kebutuhan: jumlah toko per radius kecil) Klaster pin di atas ambang jumlah [DERIVED, di setting klien] dan `RadiusCircle` dari meter ke lingkaran peta

## 3. Pembeli
- [x] 3.1 TEST toggle Daftar | Peta dan kartu toko dari pin (C01, C03, E01, E02): gagal, lalu `home_page.dart` mode peta berbagi state hasil dengan daftar
  - Verified 2026-12-12 on e33afc9: discovery_map_test C01/C03/E01/E02 + Maestro mobile-maps-C01, C03, E01 2x lulus
- [x] 3.2 TEST pencarian produk memetakan toko pemilik (C02)
  - Verified 2026-12-12 on e33afc9: Maestro mobile-maps-C02 2x lulus
- [x] 3.3 TEST pin alamat checkout dengan konfirmasi selisih GPS (C06)
  - Verified 2026-12-12 on e33afc9: cart_checkout_test (pemilih pin pada form alamat; konfirmasi selisih memakai chk_pin_map yang sudah ada)
- [x] 3.4 TEST `order_map` sejak ACCEPTED tanpa PIN (C07)
  - Verified 2026-12-12 on e33afc9: orders_test C07 + Maestro mobile-maps-C07 2x lulus

## 4. Penjual
- [x] 4.1 TEST `MapPinPicker` menggantikan lat/lng teks di wizard dan `store_page.dart`; radius di luar batas dan lokasi palsu (C08, C09, N03, N04)
  - Verified 2026-12-12 on e33afc9: onboarding_test (C09 lokasi saya, N04 lokasi palsu, N03, wizard pin) + Maestro C08, C09 2x lulus
- [x] 4.2 TEST `order_buyer_map` hanya setelah ACCEPTED (C10)
  - Verified 2026-12-12 on e33afc9: orders_test C10 + Maestro mobile-maps-C10 2x lulus

## 5. E2E dan verifikasi
- [x] 5.1 Alur Maestro `.maestro/flows/mobile-maps/*.yaml` (C01-C03, C06-C10, E01, E02) dengan runner `scripts/e2e-maps.sh` (seed toko sekitar, restore setting); lulus dua putaran berturut-turut
  - Verified 2026-12-12 on e33afc9: scripts/e2e-maps.sh all: 8/8 lulus dua putaran berturut-turut (C06 dan E02 dibuktikan di tes widget, lihat spec)
- [x] 5.2 Playwright api (C05, N01, N02, M01) dua kali; `cargo test --workspace`, fmt, clippy; `flutter analyze` + `flutter test` kedua app
  - Verified 2026-12-12 on e33afc9: cargo fmt/clippy -D warnings bersih, cargo test --workspace 490 lulus 0 gagal; flutter analyze bersih, buyer 168 + seller 135 tes lulus; Playwright 4/4 dua kali
- [ ] 5.3 `openspec validate --all --strict`, `scripts/check-traceability.sh`, `scripts/check-test-inventory.sh`
- [ ] 5.4 Perbarui `frd-traceability.md` (BUY-DISC-01/03, BUY-CHK-01, SEL-AUTH-01, SEL-STO-01, SEL-ORD-01: tambah skenario mobile-maps) dan `dod.md` dengan bukti
