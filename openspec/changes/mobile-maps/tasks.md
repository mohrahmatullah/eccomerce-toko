## 0. Gate 0
- [ ] 0.1 Gate 0 decisions complete in design.md
- [ ] 0.2 Pemilik menyetujui pengunduhan package peta (`flutter_map` + `latlong2`, FRD §8) untuk kedua app
  - Status 2026-12-12: DITOLAK SEMENTARA ("jangan tambah package dulu"); kode di bawah tidak boleh dimulai sebelum disetujui
- [ ] 0.3 Sumber tile `staging`/`prod` berizin diisi pemilik (`MAP_TILE_URL`); OSM publik hanya untuk `dev` [VERIFY]

## 1. Backend
- [ ] 1.1 TEST setting `store_map_precision_m` (default 100, rentang 50-1000) di migrasi baru pada DB bersih: gagal, lalu migrasi forward-only
- [ ] 1.2 TEST `map_point` dibulatkan ke kisi, deterministik, tidak memuat titik persis, hanya toko ACTIVE dalam radius (mobile-maps-C05, N01, N02): gagal, lalu implementasi di `services`/`dto` discovery
- [ ] 1.3 TEST `buyer_point` pada detail pesanan penjual null sebelum ACCEPTED, 404 untuk toko lain (mobile-maps-C10, M01): gagal, lalu implementasi
- [ ] 1.4 Regenerasi `openapi/openapi.json` dan `gen_dart_api.py mobile-buyer mobile-seller` (tambah skema ke `MODELS`); `--check` bersih

## 2. Komponen peta bersama (setelah 0.2)
- [ ] 2.1 TEST widget `DdkMap`: atribusi tampil, tombol pusatkan, galat tile menampilkan pesan, reduce-motion tanpa animasi kamera: gagal, lalu implementasi `core/map/` di kedua app
- [ ] 2.2 TEST pin bukan warna saja: buka = penuh + label "Buka", tutup = kosong + label "Tutup" (mobile-maps-C04): gagal, lalu `StorePin`
- [ ] 2.3 Klaster pin di atas ambang jumlah [DERIVED, di setting klien] dan `RadiusCircle` dari meter ke lingkaran peta

## 3. Pembeli
- [ ] 3.1 TEST toggle Daftar | Peta dan kartu toko dari pin (C01, C03, E01, E02): gagal, lalu `home_page.dart` mode peta berbagi state hasil dengan daftar
- [ ] 3.2 TEST pencarian produk memetakan toko pemilik (C02)
- [ ] 3.3 TEST pin alamat checkout dengan konfirmasi selisih GPS (C06)
- [ ] 3.4 TEST `order_map` sejak ACCEPTED tanpa PIN (C07)

## 4. Penjual
- [ ] 4.1 TEST `MapPinPicker` menggantikan lat/lng teks di wizard dan `store_page.dart`; radius di luar batas dan lokasi palsu (C08, C09, N03, N04)
- [ ] 4.2 TEST `order_buyer_map` hanya setelah ACCEPTED (C10)

## 5. E2E dan verifikasi
- [ ] 5.1 Alur Maestro `.maestro/flows/mobile-maps/*.yaml` (C01-C03, C06-C10, E01, E02) dengan runner `scripts/e2e-maps.sh` (seed toko sekitar, restore setting); lulus dua putaran berturut-turut
- [ ] 5.2 Playwright api (C05, N01, N02, M01) dua kali; `cargo test --workspace`, fmt, clippy; `flutter analyze` + `flutter test` kedua app
- [ ] 5.3 `openspec validate --all --strict`, `scripts/check-traceability.sh`, `scripts/check-test-inventory.sh`
- [ ] 5.4 Perbarui `frd-traceability.md` (BUY-DISC-01/03, BUY-CHK-01, SEL-AUTH-01, SEL-STO-01, SEL-ORD-01: tambah skenario mobile-maps) dan `dod.md` dengan bukti
