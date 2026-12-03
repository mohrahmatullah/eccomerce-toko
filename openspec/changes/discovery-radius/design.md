## Gate 0 decisions
### Actors and role matrix
| Role | Action | Grant/Refuse |
|---|---|---|
| BUYER | discovery, detail toko/produk, baca ulasan | Grant (di dalam radius efektif) |
| SELLER | `/buyer/discover/*`, `/buyer/stores/*` | Refuse 403 `FORBIDDEN_ROLE` |
| ADMIN (semua sub-peran) | endpoint `/buyer/*` | Refuse 403 `FORBIDDEN_ROLE` |
| Tanpa token | endpoint `/buyer/*` | Refuse 401 `UNAUTHENTICATED` |

### Data model
Tanpa tabel baru. Memakai `stores` (`location`, `delivery_radius_m`, `status`, `fee_*`, `rating_*`, `last_seen_at`), `products`, `categories`, `product_images`, `reviews`, indeks `stores_loc_gix`, `stores_name_trgm`, `products_name_trgm` (FRD §5.2). Setting dibaca: `buyer_radius_options_m`, `radius_global_min_m`, `radius_global_max_m`, `mock_gps_policy`, `allow_non_id` (SYS-03), `seller_offline_after_min` (badge).
Kunci Redis: `disc:{geohash7}:{radius}:{filterhash}` TTL 30 dtk ± 10% (hanya ID + jarak kasar), `store:{id}:card`, `store:{id}:open`. Indeks tambahan jika perlu: komposit `products(store_id, status)` via migrasi `0050_discovery_indexes.sql` [VERIFY dengan EXPLAIN pada seed 5.000 toko].
Asumsi ongkir estimasi [DERIVED]: untuk `TIERED`, tier pertama yang memuat jarak; bila jarak melebihi tier terakhir (dalam radius layanan), tarif tier terakhir dipakai.

### API / contract table
| Route | Operation | Permission | Notes |
|---|---|---|---|
| GET /buyer/discover/stores | lat,lng,accuracy_m,is_mock,radius_m,q,category_id[],min_rating,open_only,sort,cursor,limit | AuthBuyer | `StoreCard[]` |
| GET /buyer/discover/products | + min_price,max_price, sort distance/price_asc/price_desc/newest | AuthBuyer | `ProductCard[]` |
| GET /buyer/stores/{id} | lat,lng | AuthBuyer | 404 di luar radius efektif |
| GET /buyer/stores/{id}/products | category_id,q,cursor | AuthBuyer | |
| GET /buyer/products/{id} | lat,lng | AuthBuyer | `ProductDetail` + `is_available` |
| GET /buyer/stores/{id}/reviews | cursor | AuthBuyer | baca saja |

### Errors
| Status | Code | Message | Rule |
|---|---|---|---|
| 400 | VALIDATION_ERROR | Radius tidak tersedia. | `radius_m` ∉ opsi |
| 400 | VALIDATION_ERROR | Kata kunci minimal 2 karakter. | `q` < 2 |
| 400 | VALIDATION_ERROR | Harga minimum tidak boleh lebih besar dari maksimum. | min > max |
| 400 | VALIDATION_ERROR | Limit maksimal 50. | limit > 50 |
| 400 | VALIDATION_ERROR | Cursor tidak valid. | cursor rusak |
| 400 | VALIDATION_ERROR | Lokasi di luar wilayah Indonesia. | bounding box [DERIVED] |
| 401 | UNAUTHENTICATED | Silakan masuk terlebih dahulu. | tanpa token |
| 403 | FORBIDDEN_ROLE | Anda tidak memiliki akses. | role/audience salah |
| 403 | MOCK_LOCATION_DETECTED | Matikan aplikasi lokasi palsu. | `is_mock=true`, policy BLOCK |
| 404 | NOT_FOUND | Data tidak ditemukan. | di luar radius / tidak ada |
| 429 | RATE_LIMITED | Terlalu banyak permintaan. Coba lagi nanti. | 60/menit (FRD §6.10) |

### Events
Tidak ada event. Metrik Prometheus: hit-ratio `disc:*`, latensi discovery. Alert hit-ratio < 50% (FRD §1.5).

### Test data per scenario step
- Pembeli unik per tes (`+62813<7 digit acak>`) dengan token fixture; GPS uji pusat -6.2000,106.8166.
- Toko uji dibuat via fixture API (`e2e/support/stores.ts`), titik relatif ke pusat: A 800 m radius 3000 m; B 2000 m radius 1000 m; C tutup; D tier `[{1000,0},{3000,5000}]` pada 1500 m; E disuspend. Nama unik `Toko <uuid8>`.
- Produk: "Tomat" kategori Sayur & Buah harga 18.000 kg; produk stok 3; produk `track_stock=false` stok 0; produk `track_stock=true` stok 0.
- Seed beban: 5.000 toko di `e2e/fixtures/load/seed-stores.sql` hanya untuk k6 dan pemeriksaan C07.
- Koordinat luar negeri: 35.68,139.69.

### Design system
- Design reference (ui-ux-pro-max): (gaya bersih v3: Minimalism & Swiss + Soft UI Evolution, kartu berbayangan tanpa garis, satu aksi oranye per layar) `design-system/daridanke/MASTER.md` + `tokens.css` + mockup `design-system/daridanke/mockups.html`: APK Pembeli layar 2 (beranda). Implementasi harus sesuai; selisih dengan mockup adalah FAIL, bukan kosmetik. Token Tailwind/ThemeData diturunkan dari `tokens.css`.
- Styling approach: `ThemeData` (Flutter, APK Pembeli); tokens file: `mobile-buyer/lib/core/theme/`; shared widgets: StoreCard, ProductCard, RadiusChips, EmptyState; reference: lihat Design reference di atas
### Pages (web)
Tidak ada halaman web untuk BUYER (FRD §2.1: pembeli hanya APK). Endpoint diuji lewat Playwright `request`; role lain tidak punya halaman discovery.
### Screens (mobile only)
| Platform | Role | Screen | Element ids | States | Hidden / refused | Permissions | Offline behaviour |
|---|---|---|---|---|---|---|---|
| android | BUYER | Beranda | `disc_home`, `disc_radius_chip_1000`, `disc_radius_chip_3000`, `disc_radius_chip_5000`, `disc_radius_chip_10000`, `disc_store_card_<id>`, `disc_product_card_<id>`, `disc_search_input`, `disc_filter_button` | loading, empty (`disc_empty_state`), error | di luar radius tidak tampil | ACCESS_FINE_LOCATION | cache terakhir + banner; refresh butuh online |
| android | BUYER | Filter | `disc_filter_category`, `disc_filter_price_min`, `disc_filter_price_max`, `disc_filter_open_only`, `disc_filter_apply` | validasi inline | - | - | - |
| android | BUYER | Detail toko | `store_detail`, `store_open_badge`, `store_product_list`, `store_reviews` | loading, error | - | - | cache + banner |
| android | BUYER | Detail produk | `product_detail`, `product_stock_hint`, `product_add_to_cart` | produk tak tersedia: `product_add_to_cart` nonaktif | - | - | - |
### Device journey (mobile only)
1. Pembeli membuka beranda (android) dengan GPS asli, harus melihat kartu toko terurut jarak.
2. Pembeli tap `disc_radius_chip_3000`, harus melihat hanya toko dalam 3 km.
3. Pembeli tap kartu toko, harus melihat produk dan ulasan; tap produk, harus melihat "Tersisa N" bila stok ≤ 5.
4. Pembeli di area tanpa toko, harus melihat `disc_empty_state` dengan saran perbesar radius.
### Build & release (mobile only)
| Flavor / scheme | App id | Backend URL | Signing source | Artifact | Channel |
|---|---|---|---|---|---|
| dev | com.daridanke.buyer | `--dart-define=API_BASE_URL` (throwaway) | debug keystore | APK debug | emulator |
| prod | com.daridanke.buyer | prod | CI secret `buyer.jks` | AAB | Play internal (at owner's go) |
### Browser journey
Tidak berlaku (tanpa halaman web). Perjalanan perangkat di atas adalah acuan.
### E2E scenarios
| Id | Type | Platform | Role | Page / screen | Steps | Expected | API/DB state | Data |
|---|---|---|---|---|---|---|---|---|
| discovery-radius-C01 | common | android | BUYER | Beranda | buka beranda | kartu toko terurut jarak | - | toko A,D |
| discovery-radius-C02 | common | android | BUYER | Beranda | chip 3 km | hanya dalam 3 km | - | toko A,B |
| discovery-radius-C03 | common | api | BUYER | API | q=tomt | "Tomat" muncul | - | produk Tomat |
| discovery-radius-C04 | common | api | BUYER | API | kategori+harga+open_only+sort | sesuai filter, terurut | - | beberapa produk |
| discovery-radius-C05 | common | api | BUYER | API | detail toko/produk/ulasan | lengkap, "Tersisa 3" | - | toko A, produk stok 3 |
| discovery-radius-C06 | common | api | BUYER | API | tier 1500 m | estimated_fee 5000 | - | toko D |
| discovery-radius-C07 | common | api | BUYER | API | 1 permintaan pada seed 5000 | < 300 ms | - | seed beban |
| discovery-radius-C08 | common | api | BUYER | API | 800 m, radius 3000, filter 5000 | muncul distance 800 | - | toko A |
| discovery-radius-C09 | common | api | BUYER | API | halaman 1 lalu cursor | tanpa duplikat | - | 25 toko |
| discovery-radius-C10 | common | api | BUYER | API | jarak 1234 m | distance_m 1240 | - | toko pada 1234 m |
| discovery-radius-N01 | negative | api | BUYER | API | detail toko jauh | 404 NOT_FOUND | - | toko B |
| discovery-radius-N02 | negative | api | BUYER | API | radius_m=7000 | 400 Radius tidak tersedia. | - | - |
| discovery-radius-N03 | negative | api | BUYER | API | q 1 huruf | 400 | - | - |
| discovery-radius-N04 | negative | api | BUYER | API | min>max | 400 | - | - |
| discovery-radius-N05 | negative | api | BUYER | API | limit=51 | 400 | - | - |
| discovery-radius-N06 | negative | api | BUYER | API | koordinat Tokyo | 400 | - | koordinat luar |
| discovery-radius-N07 | negative | api | BUYER | API | is_mock=true | 403 MOCK_LOCATION_DETECTED | gps event tercatat | - |
| discovery-radius-N08 | negative | api | BUYER | API | 61 permintaan/menit | 429 + Retry-After | - | - |
| discovery-radius-E01 | edge | android | BUYER | Beranda | area kosong | `disc_empty_state` | - | tanpa toko |
| discovery-radius-E02 | edge | api | BUYER | API | 2000 m, radius toko 1000 | tidak muncul | - | toko B |
| discovery-radius-E03 | edge | api | BUYER | API | toko tutup, open_only | tersembunyi / "Tutup" | - | toko C |
| discovery-radius-E04 | edge | api | BUYER | API | stok 0 track vs non-track | hanya non-track | - | 2 produk |
| discovery-radius-E05 | edge | api | BUYER | API | suspend toko, panggil dalam 30 dtk | tidak muncul | cache disc hangat | toko E |
| discovery-radius-E06 | edge | api | BUYER | API | produk dinonaktifkan | is_available=false | - | produk |
| discovery-radius-E07 | edge | android | BUYER | Beranda | pindah 250 m | refresh sekali setelah 5 dtk | - | 2 titik GPS |
| discovery-radius-M01 | mischief | api | SELLER | API | token seller | 403 FORBIDDEN_ROLE | - | token seller |
| discovery-radius-M02 | mischief | api | BUYER | API | ID toko jauh langsung | 404 | - | toko B |
| discovery-radius-M03 | mischief | api | BUYER | API | cursor rusak | 400 Cursor tidak valid. | - | - |
| discovery-radius-M04 | mischief | api | none | API | tanpa token | 401 UNAUTHENTICATED | - | - |
| discovery-radius-M05 | mischief | api | BUYER | API | q berisi SQL | 200 kosong, data utuh | tabel stores utuh | - |
### Open questions
None.
