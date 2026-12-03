## ADDED Requirements

### Requirement: Pencarian dan filter
**FRD**: BUY-DISC-03
Sistem SHALL mencari nama produk dan toko (`q` ≥ 2 karakter, `pg_trgm` + `unaccent`, toleran typo) dengan filter kategori (multi), harga min/max, `open_only`, rating minimum, dan urutan (jarak, harga terendah, harga tertinggi, terbaru, rating), selalu dibatasi aturan `eligible`. Validasi: `min_price ≤ max_price` dan ≥ 0, `limit` ≤ 50.

#### Scenario: Cari dengan typo
- **WHEN** pembeli mencari "tomt"
- **THEN** produk "Tomat" dari toko eligible muncul
- **E2E**: discovery-radius-C03 (playwright; api)

#### Scenario: Kombinasi filter
- **WHEN** pembeli memilih kategori, harga 5.000–20.000, `open_only=true`, urut harga terendah
- **THEN** hasil sesuai semua filter dan terurut naik
- **E2E**: discovery-radius-C04 (playwright; api)

#### Scenario: Kata kunci terlalu pendek
- **WHEN** `q` hanya 1 karakter
- **THEN** 400 `VALIDATION_ERROR` "Kata kunci minimal 2 karakter."
- **E2E**: discovery-radius-N03 (playwright; api)

#### Scenario: Harga terbalik
- **WHEN** `min_price=20000` dan `max_price=5000`
- **THEN** 400 `VALIDATION_ERROR` "Harga minimum tidak boleh lebih besar dari maksimum."
- **E2E**: discovery-radius-N04 (playwright; api)

#### Scenario: Limit berlebih
- **WHEN** `limit=51`
- **THEN** 400 `VALIDATION_ERROR` "Limit maksimal 50."
- **E2E**: discovery-radius-N05 (playwright; api)

#### Scenario: Karakter khusus
- **WHEN** `q` berisi `'; DROP TABLE stores;--`
- **THEN** respons 200 dengan daftar kosong dan data tidak berubah
- **E2E**: discovery-radius-M05 (playwright; api)

### Requirement: Detail toko dan produk
**FRD**: BUY-DISC-04
Sistem SHALL menyajikan detail toko (info, jam, radius, ongkir, ulasan) dan detail produk (foto maks 5, deskripsi, satuan, stok, "Tersisa N" bila ≤ 5, tombol tambah keranjang) dengan `GET /buyer/stores/{id}`, `/buyer/stores/{id}/products`, `/buyer/products/{id}`, `/buyer/stores/{id}/reviews`; produk yang dinonaktifkan saat dilihat SHALL ditandai tidak tersedia dan tombol nonaktif.

#### Scenario: Detail lengkap
- **WHEN** pembeli membuka detail toko lalu produk
- **THEN** info toko, daftar produk, ulasan, dan "Tersisa 3" untuk stok 3 tampil
- **E2E**: discovery-radius-C05 (playwright; api)

#### Scenario: Produk dinonaktifkan
- **WHEN** penjual menonaktifkan produk saat pembeli melihat detailnya lalu memuat ulang
- **THEN** respons menandai `is_available=false` dan tombol tambah keranjang nonaktif dengan "Produk tidak tersedia."
- **E2E**: discovery-radius-E06 (playwright; api)

#### Scenario: Detail toko di luar radius via URL langsung
- **WHEN** pembeli memanggil detail toko jauh dengan ID yang diketahui
- **THEN** 404 `NOT_FOUND` "Data tidak ditemukan."
- **E2E**: discovery-radius-M02 (playwright; api)
