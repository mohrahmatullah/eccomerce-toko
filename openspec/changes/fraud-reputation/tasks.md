## 0. Gate 0
- [ ] 0.1 Gate 0 decisions lengkap di design.md; nilai `[VERIFY]` (`cod_max_amount_regular`, `trusted_min_avg_rating`, ambang pola SEC-24, redaksi pesan keselamatan) ditetapkan owner

## 1. Data model
- [ ] 1.1 TEST migrasi (`strikes` kolom batal, `stores.demoted`, `fraud_flags`, `account_appeals`, seed pengaturan baru) di `backend/tests/migrations_fraud.rs`: see it fail. Tulis `migrations/00xx_fraud_reputation.sql`
- [ ] 1.2 TEST validasi rentang pengaturan (ambang dan tier) di `backend/tests/settings_fraud.rs`. Implement

## 2. Domain
- [ ] 2.1 TEST aturan strike (poin, kedaluwarsa, pengecualian terbukti) di `crates/domain/tests/strikes.rs`: see it fail. Implement `crates/domain/src/strikes.rs`
- [ ] 2.2 TEST ambang pembeli (3/5/7 dalam jendela) dan batas hari 30/89/91 di `crates/domain/tests/strike_thresholds.rs`. Implement
- [ ] 2.3 TEST tier kepercayaan dan batas COD per tier di `crates/domain/tests/trust.rs`. Implement `crates/domain/src/trust.rs`
- [ ] 2.4 TEST demosi/peringatan/suspend penjual (30%, 10 pesanan, 14 hari, 3/5 strike) di `crates/domain/tests/seller_effects.rs`. Implement
- [ ] 2.5 TEST kebijakan `AddressVisibility` di `crates/domain/tests/address_visibility.rs`. Implement

## 3. Service dan API
- [ ] 3.1 TEST `StrikePort` transaksional (rollback ikut) di `backend/tests/strike_tx.rs`. Implement `crates/services/src/strikes.rs`
- [ ] 3.2 TEST efek pembeli (COD ban, suspend, blacklist) dan respons `COD_BLOCKED`/`ACCOUNT_SUSPENDED` di `backend/tests/buyer_sanctions.rs`. Implement
- [ ] 3.3 TEST job `RELEASE_COD_BAN` dan `STRIKE_DECAY` dengan Clock di `backend/tests/job_strike_release.rs`. Implement `worker/handlers/strikes.rs`
- [ ] 3.4 TEST guard checkout `COD_LIMIT_EXCEEDED` dan `COD_BLOCKED` memakai domain tier di `backend/tests/checkout_cod_guard.rs`. Implement
- [ ] 3.5 TEST efek penjual (demosi di discovery, notifikasi peringatan, auto-suspend) di `backend/tests/seller_sanctions.rs`. Implement
- [ ] 3.6 TEST `GET /seller/strikes` (milik sendiri, parameter diabaikan, peran) di `backend/tests/seller_strikes.rs`. Implement `routes/seller/strikes.rs`
- [ ] 3.7 TEST `POST /admin/users/{id}/strikes/reset` (SUPER only, alasan, audit, hitung ulang) di `backend/tests/admin_strike_reset.rs`. Implement
- [ ] 3.8 TEST `POST /me/appeals` di `backend/tests/appeals.rs`. Implement
- [ ] 3.9 TEST penegakan blacklist (PHONE/DEVICE/KTP_HASH/IP) di register/login/checkout dan ganti perangkat di `backend/tests/blacklist_enforce.rs`. Implement
- [ ] 3.10 TEST cache `dev:blocked:{fp}` (invalidasi, Redis mati) di `backend/tests/blacklist_cache.rs`. Implement `cache/keys.rs` entri
- [ ] 3.11 TEST sumber IP tepercaya (XFF palsu) di `backend/tests/trusted_ip.rs`. Implement middleware
- [ ] 3.12 TEST deteksi pola SEC-24 (flag, tier turun) di `backend/tests/fraud_patterns.rs`. Implement `services/fraud_patterns.rs`, `GET /admin/fraud-flags`
- [ ] 3.13 TEST insiden mock GPS 2 vs 3 dalam 24 jam di `backend/tests/mock_gps_strike.rs`. Implement
- [ ] 3.14 TEST matriks IDOR/RBAC endpoint reputasi di `backend/tests/idor_matrix.rs` (bagian fraud). Implement guard

## 4. Web (Svelte)
- [ ] 4.1 TEST halaman `/seller/strikes` (vitest) di `web/src/routes/(seller)/seller/(app)/strikes/page.test.ts`. Implement termasuk guard peran

## 5. After code
- [ ] 5.1 Regenerasi `openapi/openapi.json`, klien TS/Dart; daftarkan handler job ke runner `notifications-worker`
- [ ] 5.2 Dokumentasi kode strike dan siapa yang meminta

## 6. Test data
- [ ] 6.1 Fixture `e2e/fixtures/fraud.ts` (strike backdated, blacklist hash, nomor/fingerprint unik, Clock hook)
- [ ] 6.2 Subflow Maestro `.maestro/subflows/seed-strikes.yaml`, `seed-cod-block.yaml`

## 7. E2E (Playwright)
- [ ] 7.1 `e2e/tests/fraud-reputation/*.spec.ts`: C01–C05, N01–N05, E01–E09, M01–M05
- [ ] 7.2 Run twice: `npx playwright test e2e/tests/fraud-reputation` green

## 7m. Mobile (Maestro)
- [ ] 7m.1 Tambah `Semantics(identifier:)` pada layar Strike seller dan banner COD / teks keselamatan buyer sesuai Screens
- [ ] 7m.2 TEST widget `mobile-seller/test/strikes/*_test.dart`, `mobile-buyer/test/checkout/cod_banner_test.dart`: see it fail. Implement
- [ ] 7m.3 `(cd mobile-buyer && flutter build apk --debug --flavor dev)` dan seller sukses `TODO(verify)`
- [ ] 7m.4 `.maestro/flows/fraud-reputation/` flow C06, C07, C08, satu file per id, `clearState: true`
- [ ] 7m.5 Run twice di emulator: `maestro test --include-tags=fraud-reputation .maestro/` green

## 8. Local gate
- [ ] 8.1 Full backend + web suites, lint, type-check, `cargo sqlx prepare --check`, contract check, `openspec validate fraud-reputation --strict`

## 9. Deploy
- [ ] 9.1 Di tangan owner
- [ ] 9.2 Mobile: AAB release dengan kunci CI, unggah Play internal (aksi owner)

## 10. Definition of Done
- [ ] 10.1 `openspec/definition-of-done.md` lulus dengan bukti
