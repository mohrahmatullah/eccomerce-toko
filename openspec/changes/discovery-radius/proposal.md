## Why
Inti DariDanKe adalah pembeli hanya melihat toko dan produk yang benar-benar melayani lokasinya. Aturan kelayakan harus dua arah (radius toko dan filter pembeli), dihitung presisi di PostGIS, cepat (p95 discovery ≤ 300 ms), dan tidak boleh dipercaya dari cache saat final. Cakupan FRD: BUY-DISC-01..04, §3.6, SYS-03, §5.3, §1.5 (kunci `disc:*`), §7.5 (budget discovery).

## What Changes
- ADDED mesin kelayakan dua arah (`eligible`) dan `discover_stores` / `distance_m` / `compute_delivery_fee` (PostGIS `ST_DWithin`, indeks GiST, jarak dibulatkan ke atas 10 m, validasi bounding box Indonesia).
- ADDED `GET /buyer/discover/stores`, `GET /buyer/discover/products` (keyset 20 item/halaman, urut jarak default), filter radius, pencarian `pg_trgm` + `unaccent`, filter kategori/harga/status buka/rating, empat urutan.
- ADDED `GET /buyer/stores/{id}`, `/buyer/stores/{id}/products`, `/buyer/products/{id}`, `/buyer/stores/{id}/reviews` (baca), dengan 404 di luar radius efektif.
- ADDED cache `disc:{geohash7}:{radius}:{filterhash}` (TTL 30 dtk, hanya ID + jarak kasar; jarak dan kelayakan dihitung ulang sebelum respons).
- ADDED layar APK Pembeli: beranda, chip radius, pencarian/filter, detail toko dan produk; skrip k6 untuk budget p95.

## Non-goals
- Pembuatan ulasan (`POST …/review`): milik `buyer-profile-reviews-privacy`; di sini hanya baca.
- Pengecekan ulang radius di checkout: milik `cart-checkout-cod`; cache discovery tidak pernah dipakai di checkout.
- Deteksi mock GPS dan Play Integrity: milik `gps-integrity`; di sini hanya menegakkan parameter `is_mock`.
- Web untuk pembeli: tidak ada (pembeli hanya APK, FRD §2.1).
- Peringkat discovery turun karena rasio auto-cancel: milik `fraud-reputation`.

## Impact
- Pages per role: BUYER: tidak ada halaman web; layar APK di bawah. Role lain: ditolak.
- APIs / events / data: FRD §6.5 (`/buyer/discover/*`, `/buyer/stores/*`, `/buyer/products/{id}`); tabel `stores`, `products`, `categories`, `product_images`, `reviews`; indeks `stores_loc_gix`, `stores_name_trgm`, `products_name_trgm`; cache `disc:*`, `store:{id}:card`, `store:{id}:open`, `cfg:*`.
- Modules called, events published or consumed: settings cache, `store-onboarding-kyc` (data toko), `catalog-products` (produk), `gps-integrity` (verdict GPS); tidak ada event.
- Builds on (accepted specs, active changes): `platform-foundation`, `auth-rbac-isolation`, `gps-integrity`, `store-onboarding-kyc`, `catalog-products`.
- Platforms: android (APK Pembeli) dan api; screens per role: BUYER: Beranda, Filter, Detail toko, Detail produk.
- E2E scenarios: 10 C, 8 N, 7 E, 5 M (Playwright api; Maestro android: C01, C02, E01, E07).

## Risks
- Hit-ratio cache rendah atau data basi: selalu hitung ulang jarak dan status dari DB, alert hit-ratio < 50% (FRD §1.5).
- Performa pada 5.000 toko: indeks GiST, k6 budget p95 ≤ 300 ms.
- Ongkir tier tidak mencakup jarak tertentu: lihat asumsi di design.md.
