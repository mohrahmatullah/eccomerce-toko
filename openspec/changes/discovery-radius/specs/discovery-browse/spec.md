## ADDED Requirements

### Requirement: Beranda toko dan produk terdekat
**FRD**: BUY-DISC-01
Sistem SHALL menampilkan daftar toko dan produk eligible dengan kartu toko (nama, foto, jarak km 1 desimal, rating, Buka/Tutup, estimasi ongkir, min order) dan kartu produk (foto, nama, harga/satuan, nama toko, jarak), 20 item per halaman, urut jarak naik. App SHALL menampilkan keadaan kosong dengan saran perbesar radius, dan me-refresh otomatis bila GPS berubah > 200 m (debounce 5 dtk).

#### Scenario: Beranda dengan toko terdekat
- **WHEN** pembeli dengan GPS asli membuka beranda
- **THEN** daftar toko terurut jarak tampil dengan kartu lengkap
- **E2E**: discovery-radius-C01 (maestro; android)

#### Scenario: Tidak ada toko
- **WHEN** tidak ada toko eligible
- **THEN** layar "Belum ada toko di sekitar Anda. Coba perbesar radius." tampil
- **E2E**: discovery-radius-E01 (maestro; android)

#### Scenario: GPS berpindah
- **WHEN** posisi berubah 250 m
- **THEN** daftar dimuat ulang sekali setelah 5 dtk
- **E2E**: discovery-radius-E07 (maestro; android)

#### Scenario: Toko tutup dan open_only
- **WHEN** toko tutup dan klien memakai `open_only=true` atau tidak
- **THEN** toko tidak tampil bila `open_only=true`, dan tampil berlabel "Tutup" bila tidak
- **E2E**: discovery-radius-E03 (playwright; api)

#### Scenario: Stok produk
- **WHEN** produk `track_stock=true` stok 0 dan produk `track_stock=false` stok 0
- **THEN** produk pertama tidak tampil, kedua tampil
- **E2E**: discovery-radius-E04 (playwright; api)

### Requirement: Filter radius pembeli
**FRD**: BUY-DISC-02
Sistem SHALL menerima `radius_m` hanya dari `buyer_radius_options_m` (default 1000, 3000, 5000, 10000) dan tidak lebih dari `radius_global_max_m`; app menampilkan chip dan menyimpan pilihan lokal; filter diterapkan server-side.

#### Scenario: Pilih chip 3 km
- **WHEN** pembeli memilih chip 3 km
- **THEN** hanya toko dalam 3 km dan radius layanannya yang tampil
- **E2E**: discovery-radius-C02 (maestro; android)

#### Scenario: Radius tidak tersedia
- **WHEN** klien mengirim `radius_m=7000`
- **THEN** 400 `VALIDATION_ERROR` "Radius tidak tersedia." dan tidak ada data
- **E2E**: discovery-radius-N02 (playwright; api)

### Requirement: Akses discovery hanya pembeli dan batas laju
**FRD**: §2.2
Sistem SHALL membatasi `/buyer/discover/*` untuk `BUYER` (audience `daridanke-buyer`), menolak `is_mock=true` dengan `MOCK_LOCATION_DETECTED`, dan membatasi 60 permintaan/menit/pembeli (§6.10). Teks id-ID.

#### Scenario: Token penjual
- **WHEN** token `SELLER` memanggil `GET /buyer/discover/stores`
- **THEN** 403 `FORBIDDEN_ROLE` "Anda tidak memiliki akses." tanpa data
- **E2E**: discovery-radius-M01 (playwright; api)

#### Scenario: Tanpa token
- **WHEN** klien memanggil tanpa Authorization
- **THEN** 401 `UNAUTHENTICATED` "Silakan masuk terlebih dahulu."
- **E2E**: discovery-radius-M04 (playwright; api)

#### Scenario: Mock location
- **WHEN** klien mengirim `is_mock=true` dengan `mock_gps_policy=BLOCK`
- **THEN** 403 `MOCK_LOCATION_DETECTED` "Matikan aplikasi lokasi palsu." dan tidak ada data
- **E2E**: discovery-radius-N07 (playwright; api)

#### Scenario: Melebihi batas laju
- **WHEN** pembeli mengirim permintaan ke-61 dalam semenit
- **THEN** 429 `RATE_LIMITED` "Terlalu banyak permintaan. Coba lagi nanti." dengan header `Retry-After`
- **E2E**: discovery-radius-N08 (playwright; api)
