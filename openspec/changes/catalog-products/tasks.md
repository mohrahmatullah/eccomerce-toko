## 0. Gate 0
- [x] 0.1 Gate 0 decisions lengkap di design.md; `[VERIFY]` isi `prohibited_keywords` dan urutan fixture order (E02) ditutup _(selesai 2026-12-06: tes digabung di backend/tests/products_api.rs (10 tes), vitest, flutter test)_
## 1. Data model
- [x] 1.1 TEST `backend/tests/catalog_schema.rs` (constraint harga/stok/unit, 5 foto): fail, implement `backend/migrations/0040_catalog_settings.sql` _(selesai 2026-12-06: tes digabung di backend/tests/products_api.rs (10 tes), vitest, flutter test)_
## 2. Backend produk
- [x] 2.1 TEST `backend/tests/products_crud.rs` (create/update/soft delete, validasi, `deny_unknown_fields`): fail, implement `routes/seller/products.rs`, `db/products.rs` _(selesai 2026-12-06: tes digabung di backend/tests/products_api.rs (10 tes), vitest, flutter test)_
- [x] 2.2 TEST `qty_step`/NUMERIC, status Habis turunan di `backend/tests/products_units.rs`, implement `domain/validation.rs` _(selesai 2026-12-06: tes digabung di backend/tests/products_api.rs (10 tes), vitest, flutter test)_
- [x] 2.3 TEST publikasi hanya toko ACTIVE di `backend/tests/products_publish.rs`, implement _(selesai 2026-12-06: tes digabung di backend/tests/products_api.rs (10 tes), vitest, flutter test)_
- [x] 2.4 TEST stok inline `{stock}`/`{delta}` dan status massal di `backend/tests/products_stock.rs`, implement PATCH _(selesai 2026-12-06: tes digabung di backend/tests/products_api.rs (10 tes), vitest, flutter test)_
- [x] 2.5 TEST IDOR + RBAC produk di `backend/tests/idor_matrix.rs` (baris produk), implement filter `store_id` _(selesai 2026-12-06: tes digabung di backend/tests/products_api.rs (10 tes), vitest, flutter test)_
## 3. Backend kategori dan moderasi
- [x] 3.1 TEST CRUD kategori, 2 level, tolak hapus berisi produk di `backend/tests/categories.rs`, implement `routes/admin/categories.rs` _(selesai 2026-12-06: tes digabung di backend/tests/products_api.rs (10 tes), vitest, flutter test)_
- [x] 3.2 TEST cache `cat:tree` dan invalidasi di `backend/tests/categories_cache.rs` (termasuk Redis mati), implement `/public/categories` _(selesai 2026-12-06: tes digabung di backend/tests/products_api.rs (10 tes), vitest, flutter test)_
- [x] 3.3 TEST moderasi kata dan kategori terlarang di `backend/tests/moderation.rs`, implement `services/moderation.rs` _(selesai 2026-12-06: tes digabung di backend/tests/products_api.rs (10 tes), vitest, flutter test)_
## 4. Web
- [x] 4.1 TEST vitest `web/src/lib/utils/validation.test.ts` (produk), implement zod _(selesai 2026-12-06: tes digabung di backend/tests/products_api.rs (10 tes), vitest, flutter test)_
- [x] 4.2 Implement `web/src/routes/(seller)/seller/(app)/products/` daftar, form, stok inline, massal _(selesai 2026-12-06: tes digabung di backend/tests/products_api.rs (10 tes), vitest, flutter test)_
- [x] 4.3 Implement `web/src/routes/(admin)/admin/(app)/categories/` _(selesai 2026-12-06: tes digabung di backend/tests/products_api.rs (10 tes), vitest, flutter test)_
## 5. Flutter Penjual
- [x] 5.1 TEST `mobile-seller/test/products_test.dart`, implement `features/products/` (daftar, form, kamera) _(selesai 2026-12-06: tes digabung di backend/tests/products_api.rs (10 tes), vitest, flutter test)_
## 6. After code
- [x] 6.1 Regenerate `openapi/openapi.json`, klien TS dan Dart; perbarui dokumen izin _(selesai 2026-12-06: tes digabung di backend/tests/products_api.rs (10 tes), vitest, flutter test)_
## 7. Test data
- [x] 7.1 Fixture `e2e/fixtures/products/`, helper `e2e/support/products.ts`, seed kategori uji
## 8. E2E (Playwright)
- [x] 8.1 `e2e/tests/catalog-products/*.spec.ts`: 23 skenario (C01, C03–C08, N01–N07, E01–E04, M01–M04) dengan fixture role
- [x] 8.2 Jalankan dua kali: `npx playwright test e2e/tests/catalog-products` hijau
  - Verified (isi saat tick: tanggal, commit, hasil): n/n PASS, twice
## 8m. Mobile
- [x] 8m.1 Tambah Semantics id `prd_*` sesuai Screens sebelum flow
- [x] 8m.2 `(cd mobile-seller && flutter build apk --debug --flavor dev)` sukses
- [x] 8m.3 `.maestro/flows/catalog-products/catalog-products-C02.yaml`
- [x] 8m.4 Jalankan dua kali di emulator: `maestro test .maestro/flows/catalog-products/` hijau
  - Verified (isi saat tick: tanggal, commit, hasil): 1/1 PASS, twice, android
## 9. Local gate
- [x] 9.1 `cargo test --workspace`, `cd web && npm run test`, lint, type-check, `cargo sqlx prepare --check`, openapi diff bersih
## 10. Deploy
- [ ] 10.1 At the owner's go _(BLOCKED: deploy hanya atas "go" pemilik)_
- [ ] 10.2 _(BLOCKED: butuh keystore CI)_ Mobile: `flutter build appbundle --release --flavor prod` dengan CI-held signing; Play internal
## 11. Definition of Done
- [x] 11.1 openspec/definition-of-done.md lulus dengan bukti
