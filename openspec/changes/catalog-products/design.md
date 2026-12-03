## Gate 0 decisions
### Actors and role matrix
| Role | Action | Grant/Refuse |
|---|---|---|
| SELLER | CRUD produk toko sendiri, stok, status | Grant |
| SELLER | produk toko lain | Refuse 404 `NOT_FOUND` |
| BUYER | `/seller/products*`, `/admin/categories` | Refuse 403 `FORBIDDEN_ROLE` |
| OPS_ADMIN, SUPER_ADMIN | CRUD kategori; ubah `prohibited_keywords` (SUPER_ADMIN; OPS hanya kategori dan template, FRD §2.2) | Grant |
| SUPPORT_VIEWER, DISPUTE_MEDIATOR | mutasi kategori | Refuse 403 `FORBIDDEN_ROLE` |
| Publik | `GET /public/categories` | Grant |

### Data model
`products`, `product_images`, `categories`, `media_files` sesuai FRD §5.2 (tanpa tabel baru). Setting `prohibited_keywords` (JSON array string, default `[]`) [VERIFY isi] ditambahkan ke seed di migrasi `0040_catalog_settings.sql`. Status "Habis" turunan: `track_stock AND stock = 0`.

### API / contract table
| Route | Operation | Permission | Notes |
|---|---|---|---|
| GET/POST /seller/products | list (q, status, cursor), create | AuthSeller | `ProductInput` |
| GET/PUT/DELETE /seller/products/{id} | detail, ubah, soft delete | AuthSeller (pemilik) | 404 bila bukan miliknya |
| PATCH /seller/products/{id}/stock | `{stock}` atau `{delta}` | AuthSeller | hasil ≥ 0 |
| PATCH /seller/products/{id}/status | `{status}` | AuthSeller | massal = beberapa panggilan atau body array [DERIVED] |
| GET/POST/PUT/DELETE /admin/categories | CRUD | OPS+ | hapus ditolak bila ada produk |
| GET /public/categories | pohon aktif | publik | cache `cat:tree` |

### Errors
| Status | Code | Message | Rule |
|---|---|---|---|
| 400 | VALIDATION_ERROR | Harga harus antara Rp 100 dan Rp 50.000.000. | price |
| 400 | VALIDATION_ERROR | Stok tidak boleh negatif. | stock |
| 400 | VALIDATION_ERROR | Foto harus jpg, png, atau webp maksimal 5 MB. | media |
| 400 | VALIDATION_ERROR | Maksimal 5 foto. | product_images |
| 400 | VALIDATION_ERROR | Kategori maksimal 2 level. | categories |
| 400 | VALIDATION_ERROR | Field tidak dikenal. | `deny_unknown_fields` |
| 403 | FORBIDDEN_ROLE | Anda tidak memiliki akses. | role |
| 404 | NOT_FOUND | Data tidak ditemukan. | IDOR |
| 409 | STORE_NOT_ACTIVE | Toko belum disetujui. Produk belum bisa dipublikasikan. | [DERIVED] |
| 409 | CATEGORY_NOT_EMPTY | Kategori berisi produk. Nonaktifkan saja. | [DERIVED] |
| 422 | PROHIBITED_CATEGORY | Kategori ini tidak diperbolehkan. | [DERIVED] |

### Events
Pub/Sub `ch:settings` saat `prohibited_keywords` diubah (FRD §1.5). Invalidasi cache `cat:tree` dan `store:{id}:card`. Tidak ada outbox WA.

### Test data per scenario step
- Penjual dengan toko `ACTIVE` dari fixture `e2e/support/stores.ts` (change store-onboarding-kyc); penjual kedua untuk IDOR; penjual dengan toko `PENDING_REVIEW` untuk N04.
- Foto uji: `e2e/fixtures/products/{ok.jpg,ok.webp,fake.jpg(bukan gambar),big.png(6 MB)}`.
- Kategori seed + satu kategori uji unik per tes (`cat-<uuid8>`); kategori prohibited uji; `prohibited_keywords=["kataterlarang"]` diset per tes lewat API admin SUPER_ADMIN lalu dikembalikan.
- Pesanan `PENDING_SELLER` untuk E02 lewat fixture API checkout dari change cart-checkout-cod [VERIFY urutan: tes E02 dijalankan setelah change itu; bila belum ada, memakai insert fixture langsung].

### Design system
- Design reference (ui-ux-pro-max): (gaya bersih v3: Minimalism & Swiss + Soft UI Evolution, kartu berbayangan tanpa garis, satu aksi oranye per layar) `design-system/daridanke/MASTER.md` + `tokens.css` + mockup `design-system/daridanke/mockups.html`: APK Penjual layar 3 (produk). Implementasi harus sesuai; selisih dengan mockup adalah FAIL, bukan kosmetik. Token Tailwind/ThemeData diturunkan dari `tokens.css`.
- Styling approach: Tailwind CSS (web), `ThemeData` (Flutter); tokens file: `web/tailwind.config.ts`, `mobile-seller/lib/core/theme/`; shared components: Table, Input, Modal, Badge, ImageUploader; reference: lihat Design reference di atas
### Pages (web)
| Role | Menu path | Route | Controls seen | Hidden | Refusal on direct URL | Tokens / components used | Breakpoints checked |
|---|---|---|---|---|---|---|---|
| SELLER | Produk | /seller/products | cari, filter status, stok inline, pilih massal, Tambah | menu admin | admin route → 403 | Table, Input, Badge; token `success`, `muted` | sm, md |
| SELLER | Produk → Tambah/Ubah | /seller/products/new, /seller/products/[id] | form lengkap, unggah foto, pilih satuan/kategori | produk toko lain (404) | id asing → 404 | Input, ImageUploader, Button | sm, md |
| OPS_ADMIN/SUPER_ADMIN | Kategori | /admin/categories | pohon, tambah, ubah, urut, nonaktifkan, flag prohibited | tombol hapus aktif bila berisi produk | non-admin → 403 | Table, Modal, Badge | md, lg |
### Screens (mobile only)
| Platform | Role | Screen | Element ids | States | Hidden / refused | Permissions | Offline behaviour |
|---|---|---|---|---|---|---|---|
| android | SELLER | Daftar produk | `prd_search`, `prd_add`, `prd_item_<id>`, `prd_stock_inline` | empty, loading, error | - | - | cache daftar + banner; mutasi butuh online |
| android | SELLER | Form produk | `prd_name`, `prd_price`, `prd_unit`, `prd_stock`, `prd_photo_add`, `prd_save` | validasi inline | - | CAMERA | simpan butuh online |
### Device journey (mobile only)
1. Penjual membuka daftar produk (android), tap `prd_add`, mengisi nama, harga, satuan, stok, mengambil foto, tap `prd_save`, harus melihat produk baru di daftar dengan harga dan satuan.
### Build & release (mobile only)
| Flavor / scheme | App id | Backend URL | Signing source | Artifact | Channel |
|---|---|---|---|---|---|
| dev | com.daridanke.seller | `--dart-define=API_BASE_URL` (throwaway) | debug keystore | APK debug | emulator |
| prod | com.daridanke.seller | prod | CI secret `seller.jks` | AAB | Play internal (at owner's go) |
### Browser journey
1. Penjual membuka /seller/products, menekan Tambah, mengisi form valid, harus melihat produk di daftar.
2. Penjual mengubah stok inline menjadi 20, harus melihat angka 20 setelah muat ulang.
3. OPS_ADMIN membuka /admin/categories, menambah subkategori, harus melihatnya di pohon.
### E2E scenarios
| Id | Type | Platform | Role | Page / screen | Steps | Expected | API/DB state | Data |
|---|---|---|---|---|---|---|---|---|
| catalog-products-C01 | common | web | SELLER | /seller/products/new | isi form, simpan | produk di daftar | products baris ACTIVE | toko ACTIVE |
| catalog-products-C02 | common | android | SELLER | form produk | isi, foto, simpan | produk di daftar | products baris | toko ACTIVE |
| catalog-products-C03 | common | web | SELLER | /seller/products | cari, stok inline | stok 20 | stock=20 | 2 produk |
| catalog-products-C04 | common | web | SELLER | /seller/products | pilih 3, nonaktifkan | 3 INACTIVE | status INACTIVE | 3 produk |
| catalog-products-C05 | common | web | OPS_ADMIN | /admin/categories | tambah subkategori | tampil di pohon | categories parent_id | kategori seed |
| catalog-products-C06 | common | api | publik/OPS | API | nonaktifkan lalu GET publik | tak ada di respons | cat:tree dihapus | kategori uji |
| catalog-products-C07 | common | api | SELLER | API | nama berisi kata terlarang | "Produk menunggu moderasi." | moderation_flag=true | keyword uji |
| catalog-products-C08 | common | api | SELLER | API | hapus produk dipesan | tak tampil, snapshot utuh | deleted_at terisi | produk + order |
| catalog-products-N01 | negative | api | SELLER | API | harga 50 / 60.000.000 | 400 pesan harga | tak tersimpan | toko ACTIVE |
| catalog-products-N02 | negative | api | SELLER | API | stok -1 | 400 | stok lama | produk |
| catalog-products-N03 | negative | api | SELLER | API | fake.jpg / big.png | 400 foto | tak berubah | fixtures |
| catalog-products-N04 | negative | api | SELLER | API | publikasi toko PENDING | 409 STORE_NOT_ACTIVE | produk INACTIVE | toko PENDING |
| catalog-products-N05 | negative | api | SELLER | API | kategori prohibited | 422 PROHIBITED_CATEGORY | tak dibuat | kategori prohibited |
| catalog-products-N06 | negative | api | OPS_ADMIN | API | hapus kategori berisi produk | 409 CATEGORY_NOT_EMPTY | tetap | kategori+produk |
| catalog-products-N07 | negative | api | OPS_ADMIN | API | level 3 | 400 | tak dibuat | subkategori |
| catalog-products-E01 | edge | api | SELLER | API | kg step 0.5 stok 12.5 | tersimpan NUMERIC | stock=12.500 | toko ACTIVE |
| catalog-products-E02 | edge | api | SELLER | API | ubah harga saat PENDING_SELLER | snapshot tetap | order_items.unit_price lama | order pending |
| catalog-products-E03 | edge | web | SELLER | /seller/products | stok 0 track vs non-track | "Habis" vs tersedia | stock=0 | 2 produk |
| catalog-products-E04 | edge | api | SELLER | API | foto ke-6 | 400 Maksimal 5 foto. | 5 foto | produk 5 foto |
| catalog-products-M01 | mischief | api | BUYER | API | POST /seller/products | 403 | tak ada produk | token buyer |
| catalog-products-M02 | mischief | api | SELLER A | API | PUT produk B | 404 | B utuh | 2 penjual |
| catalog-products-M03 | mischief | web | SUPPORT_VIEWER | /admin/categories | buka dan POST | penolakan, tanpa tombol | tak berubah | akun admin |
| catalog-products-M04 | mischief | api | SELLER | API | body `store_id` | 400 Field tidak dikenal. | tak berubah | toko ACTIVE |
### Open questions
None.
