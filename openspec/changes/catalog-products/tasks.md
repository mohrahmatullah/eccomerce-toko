## 0. Gate 0
- [ ] 0.1 Gate 0 decisions lengkap di design.md; `[VERIFY]` isi `prohibited_keywords` dan urutan fixture order (E02) ditutup
## 1. Data model
- [ ] 1.1 TEST `backend/tests/catalog_schema.rs` (constraint harga/stok/unit, 5 foto): fail, implement `backend/migrations/0040_catalog_settings.sql`
## 2. Backend produk
- [ ] 2.1 TEST `backend/tests/products_crud.rs` (create/update/soft delete, validasi, `deny_unknown_fields`): fail, implement `routes/seller/products.rs`, `db/products.rs`
- [ ] 2.2 TEST `qty_step`/NUMERIC, status Habis turunan di `backend/tests/products_units.rs`, implement `domain/validation.rs`
- [ ] 2.3 TEST publikasi hanya toko ACTIVE di `backend/tests/products_publish.rs`, implement
- [ ] 2.4 TEST stok inline `{stock}`/`{delta}` dan status massal di `backend/tests/products_stock.rs`, implement PATCH
- [ ] 2.5 TEST IDOR + RBAC produk di `backend/tests/idor_matrix.rs` (baris produk), implement filter `store_id`
## 3. Backend kategori dan moderasi
- [ ] 3.1 TEST CRUD kategori, 2 level, tolak hapus berisi produk di `backend/tests/categories.rs`, implement `routes/admin/categories.rs`
- [ ] 3.2 TEST cache `cat:tree` dan invalidasi di `backend/tests/categories_cache.rs` (termasuk Redis mati), implement `/public/categories`
- [ ] 3.3 TEST moderasi kata dan kategori terlarang di `backend/tests/moderation.rs`, implement `services/moderation.rs`
## 4. Web
- [ ] 4.1 TEST vitest `web/src/lib/utils/validation.test.ts` (produk), implement zod
- [ ] 4.2 Implement `web/src/routes/(seller)/seller/(app)/products/` daftar, form, stok inline, massal
- [ ] 4.3 Implement `web/src/routes/(admin)/admin/(app)/categories/`
## 5. Flutter Penjual
- [ ] 5.1 TEST `mobile-seller/test/products_test.dart`, implement `features/products/` (daftar, form, kamera)
## 6. After code
- [ ] 6.1 Regenerate `openapi/openapi.json`, klien TS dan Dart; perbarui dokumen izin
## 7. Test data
- [ ] 7.1 Fixture `e2e/fixtures/products/`, helper `e2e/support/products.ts`, seed kategori uji
## 8. E2E (Playwright)
- [ ] 8.1 `e2e/tests/catalog-products/*.spec.ts`: 23 skenario (C01, C03–C08, N01–N07, E01–E04, M01–M04) dengan fixture role
- [ ] 8.2 Jalankan dua kali: `npx playwright test e2e/tests/catalog-products` hijau
  - Verified (isi saat tick: tanggal, commit, hasil): n/n PASS, twice
## 8m. Mobile
- [ ] 8m.1 Tambah Semantics id `prd_*` sesuai Screens sebelum flow
- [ ] 8m.2 `(cd mobile-seller && flutter build apk --debug --flavor dev)` sukses
- [ ] 8m.3 `.maestro/flows/catalog-products/catalog-products-C02.yaml`
- [ ] 8m.4 Jalankan dua kali di emulator: `maestro test .maestro/flows/catalog-products/` hijau
  - Verified (isi saat tick: tanggal, commit, hasil): 1/1 PASS, twice, android
## 9. Local gate
- [ ] 9.1 `cargo test --workspace`, `cd web && npm run test`, lint, type-check, `cargo sqlx prepare --check`, openapi diff bersih
## 10. Deploy
- [ ] 10.1 At the owner's go
- [ ] 10.2 Mobile: `flutter build appbundle --release --flavor prod` dengan CI-held signing; Play internal
## 11. Definition of Done
- [ ] 11.1 openspec/definition-of-done.md lulus dengan bukti
