## 0. Gate 0
- [ ] 0.1 Gate 0 decisions lengkap di design.md; `[VERIFY]` indeks tambahan lewat EXPLAIN ditutup
## 1. Data model dan indeks
- [ ] 1.1 TEST `backend/tests/discovery_schema.rs` (indeks GiST/trgm ada, EXPLAIN memakai indeks): fail, implement `backend/migrations/0050_discovery_indexes.sql`
## 2. Domain
- [ ] 2.1 TEST unit `backend/crates/domain/src/geo.rs` (pembulatan 10 m ke atas, bounding box Indonesia, `allow_non_id`): fail, implement
- [ ] 2.2 TEST unit `domain/fee.rs` (FREE, FLAT, TIERED, jarak melewati tier terakhir): fail, implement `compute_delivery_fee`
- [ ] 2.3 TEST unit `domain/eligibility.rs` (rumus §3.6 dua arah, tepi tepat di batas): fail, implement
## 3. Backend
- [ ] 3.1 TEST `backend/tests/discover_stores.rs` (`sqlx::test`: ST_DWithin dua arah, urutan, keyset 21 baris): fail, implement `db/geo_queries.rs`
- [ ] 3.2 TEST `backend/tests/discover_products.rs` (stok/track_stock/moderation_flag/status): fail, implement
- [ ] 3.3 TEST `backend/tests/discover_search.rs` (pg_trgm typo, unaccent, filter, 4 sort): fail, implement
- [ ] 3.4 TEST `backend/tests/discover_validation.rs` (radius opsi, q, harga, limit, cursor, bounding box, mock, 401/403): fail, implement `routes/buyer/discover.rs`
- [ ] 3.5 TEST `backend/tests/discover_cache.rs` (hit, suspend dalam TTL, Redis mati, recompute): fail, implement `cache/keys.rs` + wrapper
- [ ] 3.6 TEST `backend/tests/store_detail.rs` (404 luar radius, produk toko, produk `is_available`, ulasan baca): fail, implement
- [ ] 3.7 TEST rate limit 60/menit di `backend/tests/discover_rate_limit.rs`: fail, implement
## 4. Flutter Pembeli
- [ ] 4.1 TEST `mobile-buyer/test/discovery_test.dart` (debounce 5 dtk, 200 m, chips), implement `features/discovery/` beranda dan chips
- [ ] 4.2 TEST widget `mobile-buyer/test/filter_sheet_test.dart`, implement filter/pencarian
- [ ] 4.3 Implement detail toko dan produk, indikator "Tersisa N", state kosong
## 5. After code
- [ ] 5.1 Regenerate `openapi/openapi.json`, klien Dart; perbarui dokumen izin
## 6. Test data
- [ ] 6.1 Helper `e2e/support/discovery.ts` (toko relatif ke pusat), seed beban `e2e/fixtures/load/seed-stores.sql`
## 7. E2E (Playwright)
- [ ] 7.1 `e2e/tests/discovery-radius/*.spec.ts`: skenario API (C03–C10, N01–N08, E02–E06, M01–M05) dengan token role
- [ ] 7.2 Jalankan dua kali: `npx playwright test e2e/tests/discovery-radius` hijau
  - Verified (isi saat tick: tanggal, commit, hasil): n/n PASS, twice
## 7m. Mobile
- [ ] 7m.1 Tambah Semantics id `disc_*`, `store_*`, `product_*` sebelum flow
- [ ] 7m.2 `(cd mobile-buyer && flutter build apk --debug --flavor dev)` sukses
- [ ] 7m.3 `.maestro/flows/discovery-radius/discovery-radius-{C01,C02,E01,E07}.yaml` (clearState, izin lokasi diberikan, lokasi emulator diatur lewat `setLocation`)
- [ ] 7m.4 Jalankan dua kali di emulator: `maestro test .maestro/flows/discovery-radius/` hijau (backend dev `mock_gps_policy=WARN`, frd-review A2)
  - Verified (isi saat tick: tanggal, commit, hasil): 4/4 PASS, twice, android
## 8. Local gate
- [ ] 8.1 `cargo test --workspace`, lint, type-check, `cargo sqlx prepare --check`, openapi diff bersih
- [ ] 8.2 TEST k6 `infra/k6/discovery.js` pada seed 5.000 toko: p95 ≤ 300 ms (FRD §7.5), simpan hasil
- [ ] 8.3 Alert hit-ratio `disc:*` < 50% terdefinisi di `infra/prometheus/alerts.yml`
## 9. Deploy
- [ ] 9.1 At the owner's go
- [ ] 9.2 Mobile: `(cd mobile-buyer && flutter build appbundle --release --flavor prod)` dengan CI-held signing; Play internal
## 10. Definition of Done
- [ ] 10.1 openspec/definition-of-done.md lulus dengan bukti
