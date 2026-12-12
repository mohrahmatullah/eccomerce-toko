## Why
APK Pembeli dan APK Penjual tidak punya peta sama sekali (diperiksa 2026-12-12: tidak ada package peta di `pubspec.yaml`; kartu toko dari API discovery hanya memuat `distance_m`; penjual mengisi titik toko lewat kolom teks lat/lng di `store_page.dart`). FRD §8 sudah menetapkan peta (`flutter_map` + OSM) dan beberapa AC menyebut peta (SEL-AUTH-01 pin titik toko, SEL-STO-01 pratinjau lingkaran radius, SEL-ORD-01 titik pembeli, checkout pin alamat), tetapi tidak ada AC untuk tampilan peta pada pencarian toko dan produk. Pemilik meminta tampilan peta pada pencarian toko/produk (2026-12-12); celah FRD dicatat di `frd-review.md` A105. FRD: BUY-DISC-01..03, BUY-CHK-01, SEL-AUTH-01, SEL-STO-01, SEL-ORD-01.

## What Changes
- Pembeli: toggle Daftar | Peta pada Beranda/pencarian; pin toko (hasil filter, radius, dan kata kunci yang sama dengan daftar), titik pembeli, lingkaran radius, kartu toko saat pin diketuk, daftar teks sebagai padanan aksesibel.
- Backend: `map_point` pada kartu toko discovery, koordinat dibulatkan ke kisi ~100 m (`store_map_precision_m` [DERIVED] di `system_settings`); koordinat persis tidak pernah keluar ke pembeli.
- Penjual: pemilih pin titik toko (wizard langkah 3 dan halaman Toko, menggantikan kolom lat/lng) dengan pratinjau lingkaran radius; peta titik antar pada detail pesanan (pin persis hanya setelah ACCEPTED).
- Pembeli: pin alamat pada checkout dan peta titik antar pada detail pesanan (mockup APK Pembeli no. 4).
- Komponen peta bersama `core/map/` di kedua app, sumber tile dapat diganti lewat konfigurasi.

## Non-goals
- Peta web (`/seller`, `/admin`): MapLibre/Leaflet sudah dirujuk FRD §8 dan di luar permintaan ini.
- Navigasi belokan-demi-belokan, pelacakan GPS penjual langsung, geocoding/pencarian alamat (`Nominatim`): tidak di v1.
- Mengubah rumus discovery, radius efektif, atau jarak (tetap dihitung server dari titik asli).

## Impact
- Pages per role: BUYER: Beranda (mode peta), Checkout (pin alamat), Detail pesanan (peta); SELLER: Wizard toko langkah 3, Toko, Detail pesanan.
- APIs / events / data: `GET /buyer/discover/stores` dan `/products` mendapat `map_point` (aditif), `GET /buyer/orders/{id}` mendapat `delivery_point`, `GET /seller/store` mendapat `location`; setting `store_map_precision_m`; tanpa tabel baru. Respons bertipe `json!` tidak ada di skema OpenAPI, sehingga `openapi.json` tidak berubah (diverifikasi); model Dart ditulis tangan.
- Modules called: discovery-radius, store-onboarding-kyc, cart-checkout-cod, order-lifecycle-handover, gps-integrity (mock location).
- Builds on: `discovery-radius`, `store-onboarding-kyc`, `order-lifecycle-handover`.
- Platforms: android; screens per role: BUYER 3, SELLER 3.
- E2E scenarios: Playwright api (koordinat), Maestro android (peta), tes widget Dart.

## Risks
- Package peta belum disetujui diunduh (keputusan pemilik 2026-12-12: "jangan tambah package dulu"); implementasi menunggu persetujuan (tasks 0.2).
- Kebijakan tile OSM melarang pemakaian berat tanpa tile server sendiri atau penyedia berizin: dev memakai OSM, produksi [VERIFY] (tasks 0.3).
- Pembulatan ~100 m masih membuka area rumah penjual: dipilih pemilik; nilai dapat diubah dari setting tanpa rilis.
