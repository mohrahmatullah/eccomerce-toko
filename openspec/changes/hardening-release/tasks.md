## 0. Gate 0
- [ ] 0.1 Gate 0 decisions complete in design.md
- [ ] 0.2 Owner confirms load profile (FRD §1.4 "10 req/s puncak ×10") [VERIFY] and CI provider (workflow path) [VERIFY]
- [ ] 0.3 Host tools installed or CI runner prepared: `cargo`, `flutter`, `adb`, `emulator`, `maestro`, `k6`, `apksigner`, `mitmproxy` [VERIFY]

## 1. CI security (SEC-39)
- [ ] 1.1 TEST `scripts/checks/hardening-release-N01.sh` (planted secret fails): fail, then add secret-scan job
- [ ] 1.2 TEST `hardening-release-N02.sh` with `tools/fixtures/bad-deps/`: fail, then add `cargo deny` config `deny.toml`
- [ ] 1.3 TEST `hardening-release-C01.sh` (clean tree green): fail, then wire `cargo audit`, `npm audit`, `flutter pub outdated`, SAST

## 2. Flutter hardening (SEC-40)
- [ ] 2.0 Ikon peluncur kedua APK dari `design-system/daridanke/logo/daridanke-app-icon.svg` (adaptive icon Android, semua densitas) dan layar pembuka dari logo susun; wordmark diubah menjadi kurva sebelum rilis Play Store. Logo dan mockup disetujui pemilik 2026-12-02.
- [ ] 2.1 TEST `hardening-release-C06.sh` (manifest flags, minSdk 26, R8, obfuscation): fail, then configure both `android/app/build.gradle`, `AndroidManifest.xml`, `network_security_config.xml`
- [ ] 2.2 TEST SPKI pinning unit in `mobile-buyer/test/core/cert_pinning_test.dart` and `mobile-seller/test/core/cert_pinning_test.dart`: fail, then implement `cert_pinning.dart`; add `insecure_connection_notice`
- [ ] 2.3 TEST `hardening-release-C21.sh` (FLAG_SECURE on PIN/KYC): fail, then implement via platform channel
- [ ] 2.4 TEST `hardening-release-N05.sh` (keystore in git): fail, then add `.gitignore` rules and pre-commit/CI check

## 3. Cross-module acceptance (backend + API)
- [ ] 3.1 Generate `e2e/fixtures/frd-routes.json`, `rbac-matrix.json`, `openapi/error_codes.json` generators; TEST `hardening-release-C03.spec.ts`: fail, then fix gaps
- [ ] 3.2 TEST `hardening-release-C04.spec.ts` + `M01`, `M02`, `N03`, `M03`, `M04`, `M05` (matrix and token isolation): fail, then fix gaps in extractors
- [ ] 3.3 TEST exhaustive state machine in `backend/tests/state_machine_props.rs` (domain vs DB trigger, includes T21) and `hardening-release-N08.spec.ts`: fail, then fix mismatches
- [ ] 3.4 TEST concurrency `hardening-release-E01.spec.ts`, `E02`, `N07`: fail, then fix races
- [ ] 3.5 TEST worker clock matrix in `backend/tests/worker_clock.rs`: fail, then fix handlers
- [ ] 3.6 TEST `sessions:revoke-all` in `backend/tests/revoke_all.rs` and `hardening-release-C15.spec.ts`: fail, then implement CLI and `auth_min_iat` check
- [ ] 3.7 TEST Redis-down behaviour in `hardening-release-E08.spec.ts`: fail, then fix degradation paths
- [ ] 3.8 TEST error-code mappers `hardening-release-C17.sh` and `N06.sh` (Dart in both apps, TS): fail, then complete mappers

## 4. NFR verification
- [ ] 4.1 `infra/seed/stores_5000.sql` + k6 scripts `tools/k6/*.js`; TEST `hardening-release-E06.sh`: fail, then tune queries/indexes if over budget
- [ ] 4.2 TEST `hardening-release-E05.sh` (two workers, two APIs) and `E07.sh` (old binary, new schema)
- [ ] 4.3 TEST `hardening-release-E09.sh` (`/metrics` series, `promtool check rules`): fail, then add alert rules `infra/alerts.yml`
- [ ] 4.4 Add Firefox and WebKit projects to `e2e/playwright.config.ts`; TEST `hardening-release-C08.spec.ts`
- [ ] 4.5 TEST `hardening-release-C09.spec.ts` (axe via `@axe-core/playwright`) and `C19.sh` (tap target guideline)
- [ ] 4.6 TEST format suites `hardening-release-C10.sh` across `backend`, `web`, both apps
- [ ] 4.7 TEST `hardening-release-C16.sh` test inventory; `E10.sh` restore drill script `scripts/restore-drill.sh`

## 5. Operations and release
- [ ] 5.1 TEST `hardening-release-C02.sh` migrations twice on PG16+PostGIS3: fail, then fix
- [ ] 5.2 CI workflow: build both AAB with separate CI secrets; TEST `hardening-release-C12.sh`, `C05.sh`
- [ ] 5.3 `scripts/check-golive.sh` (TEST `C13.sh`), runbooks `docs/runbooks/{wa-down,db-failover,settings-rollback,mass-session-revoke}.md`, `scripts/check-runbooks.sh` (TEST `C20.sh`)
- [ ] 5.4 `scripts/check-traceability.sh` (TEST `C14.sh`) against `openspec/frd-traceability.md`
- [ ] 5.5 Document implementation order (FRD §8.5) in `docs/implementation-order.md`

## 6. After code
- [ ] 6.1 Docs updated: `docs/ci.md`, `docs/nfr-budgets.md`; contracts regenerated

## 7. Test data
- [ ] 7.1 `e2e/fixtures/world.ts`, `tools/fixtures/bad-deps/`, backup fixture for restore drill

## 8. E2E (Playwright)
- [ ] 8.1 `e2e/tests/hardening-release/*.spec.ts`: C03, C04, C08, C09, C15, N03, N07, N08, E01, E02, E08, M01–M05
- [ ] 8.2 Run twice: `npx playwright test e2e/tests/hardening-release` green

## 8m. Mobile (Maestro)
- [ ] 8m.1 Ids `offline_banner`, `discovery_list`, `insecure_connection_notice` present in both apps before flows
- [ ] 8m.2 Debug APKs build (TODO(verify) `flutter build apk --debug --flavor dev` in each app)
- [ ] 8m.3 `.maestro/flows/hardening-release/` flows C11, C18, N04, clean state each
- [ ] 8m.4 Run twice on emulators (API 26 and latest): `maestro test --include-tags=hardening-release .maestro/` green

## 9. Local gate
- [ ] 9.1 Full backend + web + Flutter suites, all `scripts/checks/*.sh`, lint, type-check, migration check, contract check

## 10. Deploy
- [ ] 10.1 At the owner's go; run `check-golive.sh` on staging; resolve every `NEEDS-HUMAN` item
- [ ] 10.2 Release AAB with CI-held `buyer.jks` and `seller.jks`; Play internal track

## 11. Definition of Done
- [ ] 11.1 openspec/definition-of-done.md passes with evidence for the whole product
