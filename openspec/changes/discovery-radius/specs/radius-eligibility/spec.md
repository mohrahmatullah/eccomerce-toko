## ADDED Requirements

### Requirement: Kelayakan dua arah toko dan pembeli
**FRD**: §3.6
Sistem SHALL menganggap toko `eligible` hanya bila `status='ACTIVE'`, `ST_DWithin(store.location, titik_pembeli, LEAST(delivery_radius_m, radius_global_max_m))`, `ST_DWithin(store.location, titik_pembeli, LEAST(buyer_filter_m, radius_global_max_m))`, dan `delivery_radius_m ≥ radius_global_min_m`. Produk SHALL muncul hanya bila toko `eligible`, produk `ACTIVE`, tidak `moderation_flag`, dan (stok > 0 atau `track_stock=false`).

#### Scenario: Pembeli di dalam kedua radius
- **WHEN** pembeli berjarak 800 m dari toko beradius 3000 m dengan filter 5000 m
- **THEN** toko dan produk aktifnya muncul dengan `distance_m` 800
- **E2E**: discovery-radius-C08 (playwright; api)

#### Scenario: Di luar radius layanan toko
- **WHEN** pembeli berjarak 2000 m dari toko beradius 1000 m, filter 5000 m
- **THEN** toko dan produknya tidak muncul
- **E2E**: discovery-radius-E02 (playwright; api)

#### Scenario: Toko di luar radius tidak bisa di-enumerasi
- **WHEN** pembeli memanggil `GET /buyer/stores/{id}` untuk toko di luar radius efektif
- **THEN** 404 `NOT_FOUND` "Data tidak ditemukan." tanpa membedakan toko tidak ada atau terlalu jauh
- **E2E**: discovery-radius-N01 (playwright; api)

### Requirement: Mesin geolokasi dan ongkir estimasi
**FRD**: SYS-03
Sistem SHALL menyediakan `discover_stores(point, filter_m, filters, cursor)`, `distance_m(store, point)`, dan `compute_delivery_fee(store, distance)` memakai indeks GiST `stores.location`; jarak dibulatkan ke atas pada 10 m; koordinat di luar bounding box Indonesia ditolak kecuali `allow_non_id=true`. `estimated_fee` kartu toko = `compute_delivery_fee` (FREE, FLAT, atau tier pertama yang memuat jarak).

#### Scenario: Pembulatan jarak
- **WHEN** jarak geodesik sebenarnya 1234 m
- **THEN** `distance_m` = 1240
- **E2E**: discovery-radius-C10 (playwright; api)

#### Scenario: Estimasi ongkir bertingkat
- **WHEN** toko bertier `[{up_to_m:1000,fee:0},{up_to_m:3000,fee:5000}]` dan pembeli berjarak 1500 m
- **THEN** `estimated_fee` = 5000
- **E2E**: discovery-radius-C06 (playwright; api)

#### Scenario: Koordinat di luar Indonesia
- **WHEN** klien mengirim lat 35.68, lng 139.69 saat `allow_non_id=false`
- **THEN** 400 `VALIDATION_ERROR` "Lokasi di luar wilayah Indonesia." [DERIVED] dan tidak ada daftar dikembalikan
- **E2E**: discovery-radius-N06 (playwright; api)

### Requirement: Kueri spasial dan paginasi keyset
**FRD**: §5.3
Sistem SHALL mengurutkan `ORDER BY distance_m, id`, mengambil `limit+1` baris, dan memakai kursor opaque `(distance_m, id)`; `limit` ≤ 50 (default 20).

#### Scenario: Halaman berikutnya
- **WHEN** klien memanggil dengan `next_cursor` dari halaman sebelumnya
- **THEN** item berikutnya muncul tanpa duplikat atau lompatan, dan `next_cursor` null di halaman terakhir
- **E2E**: discovery-radius-C09 (playwright; api)

#### Scenario: Kursor dirusak
- **WHEN** klien mengirim `cursor` acak yang tidak dapat didekode
- **THEN** 400 `VALIDATION_ERROR` "Cursor tidak valid." dan tidak ada data
- **E2E**: discovery-radius-M03 (playwright; api)

### Requirement: Cache discovery tidak menentukan hasil akhir
**FRD**: §1.5 (kunci `disc:*`)
Sistem SHALL menyimpan di Redis hanya ID toko dan jarak kasar per sel geohash7 (TTL 30 dtk ± jitter 10%) dan SHALL menghitung ulang jarak, status buka, dan kelayakan dari PostgreSQL sebelum respons; bila Redis mati, jalur turun ke DB.

#### Scenario: Toko disuspend saat cache hangat
- **WHEN** toko disuspend dan pembeli memanggil discovery dalam 30 dtk
- **THEN** toko tidak muncul
- **E2E**: discovery-radius-E05 (playwright; api)

### Requirement: Budget kinerja discovery
**FRD**: §7.5 (performa)
Sistem SHALL memenuhi p95 discovery ≤ 300 ms pada 5.000 toko, diverifikasi skrip k6 dengan seed 5.000 toko.

#### Scenario: Uji beban discovery
- **WHEN** k6 menjalankan profil discovery pada seed 5.000 toko
- **THEN** p95 ≤ 300 ms dan tingkat galat < 1%
- **E2E**: discovery-radius-C07 (playwright; api) menjalankan pemeriksaan pembanding ringan (satu permintaan < 300 ms pada seed uji); k6 penuh ada di tasks 8.2
