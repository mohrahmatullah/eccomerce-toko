## ADDED Requirements

### Requirement: CRUD produk penjual
**FRD**: SEL-PRD-01
Sistem SHALL membiarkan penjual toko `ACTIVE` membuat, mengubah, dan menghapus (soft delete) produk dengan batas: nama 3–100 karakter, deskripsi ≤ 2000, harga 100–50.000.000 Rupiah bulat, stok 0–100.000 atau `track_stock=false`, 1–5 foto, satuan dari enum FRD §5.2. Produk hanya dapat dipublikasikan bila toko `ACTIVE`. Stok 0 pada `track_stock=true` SHALL tampil "Habis" (status turunan) [DERIVED], dan perubahan harga tidak mengubah snapshot pesanan.

#### Scenario: Tambah produk valid di web
- **WHEN** penjual mengisi form produk dengan data valid dan menekan Simpan
- **THEN** produk tersimpan `ACTIVE`, tampil di daftar, dan cache `store:{id}:card` dihapus
- **E2E**: catalog-products-C01 (playwright; web)

#### Scenario: Tambah produk di APK
- **WHEN** penjual menambah produk dengan foto dari kamera di APK Penjual
- **THEN** produk tampil di daftar produk APK dengan harga dan satuan
- **E2E**: catalog-products-C02 (maestro; android)

#### Scenario: Hapus produk (soft delete)
- **WHEN** penjual menghapus produk yang pernah dipesan
- **THEN** produk tidak tampil di daftar dan discovery, baris `deleted_at` terisi, dan `order_items` lama tetap memuat nama dan harga snapshot
- **E2E**: catalog-products-C08 (playwright; api)

#### Scenario: Harga di luar rentang
- **WHEN** penjual mengirim harga 50 atau 60.000.000
- **THEN** sistem menolak dengan 400 `VALIDATION_ERROR` "Harga harus antara Rp 100 dan Rp 50.000.000." dan tidak menyimpan
- **E2E**: catalog-products-N01 (playwright; api)

#### Scenario: Stok negatif
- **WHEN** penjual mengirim stok -1
- **THEN** sistem menolak dengan 400 `VALIDATION_ERROR` "Stok tidak boleh negatif." dan stok lama tetap
- **E2E**: catalog-products-N02 (playwright; api)

#### Scenario: Foto format tidak valid
- **WHEN** penjual melampirkan berkas yang magic-bytes-nya bukan jpg/png/webp atau > 5 MB
- **THEN** sistem menolak dengan 400 `VALIDATION_ERROR` "Foto harus jpg, png, atau webp maksimal 5 MB." dan produk tidak berubah
- **E2E**: catalog-products-N03 (playwright; api)

#### Scenario: Toko belum disetujui
- **WHEN** penjual dengan toko `PENDING_REVIEW` mempublikasikan produk `ACTIVE`
- **THEN** sistem menyimpan produk sebagai `INACTIVE` dan menolak publikasi dengan 409 `STORE_NOT_ACTIVE` "Toko belum disetujui. Produk belum bisa dipublikasikan." [DERIVED code]
- **E2E**: catalog-products-N04 (playwright; api)

#### Scenario: Produk kg berkelipatan 0,5
- **WHEN** penjual membuat produk satuan `kg` dengan `qty_step=0.5` dan stok 12,5
- **THEN** produk tersimpan dengan `NUMERIC(10,3)` dan tampil "12,5 kg"
- **E2E**: catalog-products-E01 (playwright; api)

#### Scenario: Harga berubah saat pesanan menunggu
- **WHEN** penjual mengubah harga produk yang ada di pesanan `PENDING_SELLER`
- **THEN** pesanan lama tetap memakai `unit_price` snapshot
- **E2E**: catalog-products-E02 (playwright; api)

#### Scenario: Stok 0 dan track_stock=false
- **WHEN** stok produk bertipe `track_stock=true` menjadi 0, dan produk `track_stock=false` disimpan dengan stok 0
- **THEN** produk pertama tampil "Habis" sedangkan produk kedua tetap tersedia
- **E2E**: catalog-products-E03 (playwright; web)

#### Scenario: Foto keenam
- **WHEN** penjual menambah foto ke-6
- **THEN** sistem menolak dengan 400 `VALIDATION_ERROR` "Maksimal 5 foto." dan jumlah foto tetap 5
- **E2E**: catalog-products-E04 (playwright; api)

### Requirement: Daftar produk, stok cepat, toggle massal
**FRD**: SEL-PRD-02
Sistem SHALL menampilkan daftar produk milik toko dengan pencarian nama, filter status, ubah stok cepat inline (`PATCH /seller/products/{id}/stock` dengan `{stock}` atau `{delta}`; hasil tidak boleh negatif), dan toggle aktif massal (`PATCH …/status`).

#### Scenario: Cari dan ubah stok inline
- **WHEN** penjual mencari "tomat" lalu mengubah stok inline menjadi 20
- **THEN** daftar menampilkan hanya produk cocok dan stok 20 tersimpan
- **E2E**: catalog-products-C03 (playwright; web)

#### Scenario: Toggle massal
- **WHEN** penjual memilih 3 produk dan menonaktifkan sekaligus
- **THEN** ketiganya `INACTIVE` dan tidak tampil di discovery
- **E2E**: catalog-products-C04 (playwright; web)

### Requirement: Kepemilikan dan peran pada produk
**FRD**: SEL-PRD-01
Sistem SHALL membatasi endpoint produk untuk `SELLER` pemilik toko; token `BUYER` ditolak `FORBIDDEN_ROLE`, dan produk milik toko lain mengembalikan 404 `NOT_FOUND` (cegah IDOR). Teks UI SHALL id-ID. Field tidak dikenal ditolak.

#### Scenario: Token pembeli
- **WHEN** token `BUYER` memanggil `POST /seller/products`
- **THEN** 403 `FORBIDDEN_ROLE` "Anda tidak memiliki akses." dan tidak ada produk dibuat
- **E2E**: catalog-products-M01 (playwright; api)

#### Scenario: Produk toko lain
- **WHEN** penjual A memanggil `PUT /seller/products/{id}` milik penjual B
- **THEN** 404 `NOT_FOUND` "Data tidak ditemukan." dan produk B tidak berubah
- **E2E**: catalog-products-M02 (playwright; api)

#### Scenario: Field tersisip
- **WHEN** penjual menyertakan `store_id` atau `moderation_flag=false` pada body
- **THEN** 400 `VALIDATION_ERROR` "Field tidak dikenal." dan tidak ada perubahan
- **E2E**: catalog-products-M04 (playwright; api)
