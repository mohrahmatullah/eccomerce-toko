## ADDED Requirements

### Requirement: Manajemen kategori admin dan pohon publik
**FRD**: ADM-CAT-01
Admin `OPS_ADMIN` atau `SUPER_ADMIN` SHALL dapat membuat, mengubah, mengurutkan, dan menonaktifkan kategori maksimal 2 level (flag `is_prohibited` tersedia); kategori berisi produk SHALL tidak dapat dihapus. `GET /public/categories` SHALL melayani pohon aktif dari cache `cat:tree` (TTL 10 menit) yang dihapus pada setiap CRUD. Seed kategori: FRD §5.4.

#### Scenario: Buat subkategori
- **WHEN** OPS_ADMIN membuat subkategori di bawah "Sembako"
- **THEN** kategori tampil di `/admin/categories` dan di `/public/categories` seketika setelah cache dihapus
- **E2E**: catalog-products-C05 (playwright; web)

#### Scenario: Pohon publik mengikuti perubahan
- **WHEN** admin menonaktifkan kategori lalu klien memanggil `GET /public/categories`
- **THEN** kategori nonaktif tidak ada di respons
- **E2E**: catalog-products-C06 (playwright; api)

#### Scenario: Hapus kategori berisi produk
- **WHEN** admin menghapus kategori yang masih dipakai produk
- **THEN** 409 `CATEGORY_NOT_EMPTY` "Kategori berisi produk. Nonaktifkan saja." [DERIVED code] dan kategori tetap
- **E2E**: catalog-products-N06 (playwright; api)

#### Scenario: Tingkat ketiga
- **WHEN** admin membuat kategori di bawah subkategori
- **THEN** 400 `VALIDATION_ERROR` "Kategori maksimal 2 level." dan tidak dibuat
- **E2E**: catalog-products-N07 (playwright; api)

#### Scenario: Peran tidak berhak
- **WHEN** `SUPPORT_VIEWER` atau `SELLER` memanggil `POST /admin/categories` atau membuka `/admin/categories`
- **THEN** 403 `FORBIDDEN_ROLE` "Anda tidak memiliki akses." dan halaman menampilkan penolakan tanpa tombol tambah
- **E2E**: catalog-products-M03 (playwright; web)
