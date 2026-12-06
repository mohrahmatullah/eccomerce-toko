## 0. Gate 0
- [x] 0.1 Gate 0 decisions lengkap di design.md; nilai `[VERIFY]` (`cod_max_amount_regular`, `trusted_min_avg_rating`, ambang pola SEC-24, redaksi pesan keselamatan) ditetapkan owner _(selesai 2026-12-06: design.md 'Keputusan saat apply'; tes domain di tests/fraud_rules.rs, migrasi/setting di tests/fraud_db.rs)_

## 1. Data model
- [x] 1.1 TEST migrasi (`strikes` kolom batal, `stores.demoted`, `fraud_flags`, `account_appeals`, seed pengaturan baru) di `backend/tests/migrations_fraud.rs`: see it fail. Tulis `migrations/00xx_fraud_reputation.sql` _(selesai 2026-12-06: design.md 'Keputusan saat apply'; tes domain di tests/fraud_rules.rs, migrasi/setting di tests/fraud_db.rs)_
- [x] 1.2 TEST validasi rentang pengaturan (ambang dan tier) di `backend/tests/settings_fraud.rs`. Implement _(selesai 2026-12-06: design.md 'Keputusan saat apply'; tes domain di tests/fraud_rules.rs, migrasi/setting di tests/fraud_db.rs)_

## 2. Domain
- [x] 2.1 TEST aturan strike (poin, kedaluwarsa, pengecualian terbukti) di `crates/domain/tests/strikes.rs`: see it fail. Implement `crates/domain/src/strikes.rs` _(selesai 2026-12-06: design.md 'Keputusan saat apply'; tes domain di tests/fraud_rules.rs, migrasi/setting di tests/fraud_db.rs)_
- [x] 2.2 TEST ambang pembeli (3/5/7 dalam jendela) dan batas hari 30/89/91 di `crates/domain/tests/strike_thresholds.rs`. Implement _(selesai 2026-12-06: design.md 'Keputusan saat apply'; tes domain di tests/fraud_rules.rs, migrasi/setting di tests/fraud_db.rs)_
- [x] 2.3 TEST tier kepercayaan dan batas COD per tier di `crates/domain/tests/trust.rs`. Implement `crates/domain/src/trust.rs` _(selesai 2026-12-06: design.md 'Keputusan saat apply'; tes domain di tests/fraud_rules.rs, migrasi/setting di tests/fraud_db.rs)_
- [x] 2.4 TEST demosi/peringatan/suspend penjual (30%, 10 pesanan, 14 hari, 3/5 strike) di `crates/domain/tests/seller_effects.rs`. Implement _(selesai 2026-12-06: design.md 'Keputusan saat apply'; tes domain di tests/fraud_rules.rs, migrasi/setting di tests/fraud_db.rs)_
- [x] 2.5 TEST kebijakan `AddressVisibility` di `crates/domain/tests/address_visibility.rs`. Implement _(selesai 2026-12-06: design.md 'Keputusan saat apply'; tes domain di tests/fraud_rules.rs, migrasi/setting di tests/fraud_db.rs)_

## 3. Service dan API
- [x] 3.1 TEST `StrikePort` transaksional (rollback ikut) di `backend/tests/strike_tx.rs`. Implement `crates/services/src/strikes.rs` _(selesai 2026-12-06: tests/fraud_db.rs; use case di crates/db/src/fraud.rs)_
- [x] 3.2 TEST efek pembeli (COD ban, suspend, blacklist) dan respons `COD_BLOCKED`/`ACCOUNT_SUSPENDED` di `backend/tests/buyer_sanctions.rs`. Implement _(selesai 2026-12-06: tests/fraud_db.rs; use case di crates/db/src/fraud.rs)_
- [x] 3.3 TEST job `RELEASE_COD_BAN` dan `STRIKE_DECAY` dengan Clock di `backend/tests/job_strike_release.rs`. Implement `worker/handlers/strikes.rs` _(selesai 2026-12-06: tests/fraud_db.rs; use case di crates/db/src/fraud.rs)_
- [x] 3.4 TEST guard checkout `COD_LIMIT_EXCEEDED` dan `COD_BLOCKED` memakai domain tier di `backend/tests/checkout_cod_guard.rs`. Implement _(selesai 2026-12-06: tests/fraud_api.rs + Playwright C02/N02/N04/M01-M05)_
- [x] 3.5 TEST efek penjual (demosi di discovery, notifikasi peringatan, auto-suspend) di `backend/tests/seller_sanctions.rs`. Implement _(selesai 2026-12-06: tests/fraud_db.rs; use case di crates/db/src/fraud.rs)_
- [x] 3.6 TEST `GET /seller/strikes` (milik sendiri, parameter diabaikan, peran) di `backend/tests/seller_strikes.rs`. Implement `routes/seller/strikes.rs` _(selesai 2026-12-06: tests/fraud_api.rs + Playwright C02/N02/N04/M01-M05)_
- [x] 3.7 TEST `POST /admin/users/{id}/strikes/reset` (SUPER only, alasan, audit, hitung ulang) di `backend/tests/admin_strike_reset.rs`. Implement _(selesai 2026-12-06: tests/fraud_api.rs + Playwright C02/N02/N04/M01-M05)_
- [x] 3.8 TEST `POST /me/appeals` di `backend/tests/appeals.rs`. Implement _(selesai 2026-12-06: tests/fraud_api.rs + Playwright C02/N02/N04/M01-M05)_
- [x] 3.9 TEST penegakan blacklist (PHONE/DEVICE/KTP_HASH/IP) di register/login/checkout dan ganti perangkat di `backend/tests/blacklist_enforce.rs`. Implement _(selesai 2026-12-06: tests/fraud_api.rs + Playwright C02/N02/N04/M01-M05)_
- [x] 3.10 TEST cache `dev:blocked:{fp}` (invalidasi, Redis mati) di `backend/tests/blacklist_cache.rs`. Implement `cache/keys.rs` entri _(selesai 2026-12-06: tests/fraud_api.rs + Playwright C02/N02/N04/M01-M05)_
- [x] 3.11 TEST sumber IP tepercaya (XFF palsu) di `backend/tests/trusted_ip.rs`. Implement middleware _(selesai 2026-12-06: tests/fraud_api.rs + Playwright C02/N02/N04/M01-M05)_
- [x] 3.12 TEST deteksi pola SEC-24 (flag, tier turun) di `backend/tests/fraud_patterns.rs`. Implement `services/fraud_patterns.rs`, `GET /admin/fraud-flags` _(selesai 2026-12-06: tests/fraud_db.rs; use case di crates/db/src/fraud.rs)_
- [x] 3.13 TEST insiden mock GPS 2 vs 3 dalam 24 jam di `backend/tests/mock_gps_strike.rs`. Implement _(selesai 2026-12-06: tests/fraud_db.rs; use case di crates/db/src/fraud.rs)_
- [x] 3.14 TEST matriks IDOR/RBAC endpoint reputasi di `backend/tests/idor_matrix.rs` (bagian fraud). Implement guard _(selesai 2026-12-06: tests/fraud_api.rs + Playwright C02/N02/N04/M01-M05)_

## 4. Web (Svelte)
- [x] 4.1 TEST halaman `/seller/strikes` (vitest) di `web/src/routes/(seller)/seller/(app)/strikes/page.test.ts`. Implement termasuk guard peran _(selesai 2026-12-06: lihat dod.md)_

## 5. After code
- [x] 5.1 Regenerasi `openapi/openapi.json`, klien TS/Dart; daftarkan handler job ke runner `notifications-worker` _(selesai 2026-12-06: lihat dod.md)_
- [x] 5.2 Dokumentasi kode strike dan siapa yang meminta _(selesai 2026-12-06: lihat dod.md)_

## 6. Test data
- [x] 6.1 Fixture `e2e/fixtures/fraud.ts` (strike backdated, blacklist hash, nomor/fingerprint unik, Clock hook) _(selesai 2026-12-06: lihat dod.md)_
- [x] 6.2 Subflow Maestro `.maestro/subflows/seed-strikes.yaml`, `seed-cod-block.yaml` _(selesai 2026-12-06: lihat dod.md)_

## 7. E2E (Playwright)
- [x] 7.1 `e2e/tests/fraud-reputation/*.spec.ts`: C01–C05, N01–N05, E01–E09, M01–M05 _(selesai 2026-12-06: lihat dod.md)_
- [x] 7.2 Run twice: `npx playwright test e2e/tests/fraud-reputation` green _(selesai 2026-12-06: lihat dod.md)_

## 7m. Mobile (Maestro)
- [x] 7m.1 Tambah `Semantics(identifier:)` pada layar Strike seller dan banner COD / teks keselamatan buyer sesuai Screens _(selesai 2026-12-06: lihat dod.md)_
- [x] 7m.2 TEST widget `mobile-seller/test/strikes/*_test.dart`, `mobile-buyer/test/checkout/cod_banner_test.dart`: see it fail. Implement _(selesai 2026-12-06: lihat dod.md)_
- [x] 7m.3 `(cd mobile-buyer && flutter build apk --debug --flavor dev)` dan seller sukses `TODO(verify)` _(selesai 2026-12-06: lihat dod.md)_
- [x] 7m.4 `.maestro/flows/fraud-reputation/` flow C06, C07, C08, satu file per id, `clearState: true` _(selesai 2026-12-06: lihat dod.md)_
- [x] 7m.5 Run twice di emulator: `maestro test --include-tags=fraud-reputation .maestro/` green _(selesai 2026-12-06: lihat dod.md)_

## 8. Local gate
- [x] 8.1 Full backend + web suites, lint, type-check, `cargo sqlx prepare --check`, contract check, `openspec validate fraud-reputation --strict` _(selesai 2026-12-06: lihat dod.md)_

## 9. Deploy
- [ ] 9.1 Di tangan owner _(BLOCKED: aksi owner)_
- [ ] 9.2 Mobile: AAB release dengan kunci CI, unggah Play internal (aksi owner) _(BLOCKED: aksi owner)_

## 10. Definition of Done
- [x] 10.1 `openspec/definition-of-done.md` lulus dengan bukti _(selesai 2026-12-06: dod.md)_
