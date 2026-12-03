## Why
Penjual harus dapat mengelola katalog (produk, harga, satuan, stok, foto) dan admin harus mengendalikan kategori serta konten terlarang agar discovery dan checkout memakai data yang konsisten dan aman. Cakupan FRD: SEL-PRD-01, SEL-PRD-02, SEL-PRD-03 (ditunda), ADM-CAT-01, SEC-28.

## What Changes
- ADDED CRUD produk di APK Penjual dan Web `/seller/products` (nama, deskripsi, kategori, harga, satuan, `qty_step`, `min_qty`, `max_qty_per_order`, `track_stock`, stok, 1–5 foto, status), soft delete, tampilan "Habis" saat stok 0.
- ADDED daftar produk dengan pencarian, filter status, ubah stok cepat (inline) dan toggle aktif massal.
- ADDED manajemen kategori admin (hierarki 2 level, ikon, urutan, aktif/nonaktif, flag `is_prohibited`), `/public/categories` dengan cache `cat:tree` (TTL 10 menit, dihapus saat CRUD).
- ADDED moderasi konten terlarang: `prohibited_keywords` (setting admin), `categories.is_prohibited`, `products.moderation_flag`.

## Non-goals
- SEL-PRD-03 Impor CSV: ditunda ke v1.1 (FRD §4.2 menandainya "opsional v1.1"); tidak ada requirement atau skenario.
- Pipeline unggah media (presign, magic-bytes, EXIF): milik `media-upload-pipeline`.
- Pengurangan stok saat `ACCEPTED`: milik `order-lifecycle-handover`; di sini hanya penyimpanan dan edit stok.
- Pencarian produk oleh pembeli: milik `discovery-radius`.
- Antrean moderasi di dashboard admin selain tampilan flag sederhana di detail produk (ringkasan lengkap di `admin-console`).

## Impact
- Pages per role: SELLER: `/seller/products`, `/seller/products/new`, `/seller/products/[id]`; ADMIN (OPS_ADMIN, SUPER_ADMIN): `/admin/categories`.
- APIs / events / data: `GET/POST /seller/products`, `GET/PUT/DELETE /seller/products/{id}`, `PATCH /seller/products/{id}/stock`, `PATCH /seller/products/{id}/status`, `GET/POST/PUT/DELETE /admin/categories`, `GET /public/categories` (FRD §6.4, §6.6, §6.7); tabel `products`, `product_images`, `categories`, `media_files`; setting `prohibited_keywords`; cache `cat:tree`, `store:{id}:card`.
- Modules called, events published or consumed: `media-upload-pipeline` (foto), `store-onboarding-kyc` (status toko `ACTIVE`), `platform-foundation` (settings cache, audit).
- Builds on (accepted specs, active changes): `platform-foundation`, `auth-rbac-isolation`, `media-upload-pipeline`, `store-onboarding-kyc`.
- Platforms: web dan android (APK Penjual); screens per role: SELLER: daftar produk, form produk.
- E2E scenarios: 8 C, 7 N, 4 E, 4 M (Playwright web/API; Maestro android: C02).

## Risks
- Produk terlarang lolos: kata kunci dan kategori terlarang dicek server saat simpan dan edit; daftar awal kosong dan wajib diisi pemilik sebelum go-live `[VERIFY]` (frd-review A6).
- Cache kategori basi: hapus aktif pada setiap CRUD, tes invalidasi wajib.
