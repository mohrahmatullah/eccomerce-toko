## 0. Gate 0
- [ ] 0.1 Gate 0 decisions complete in design.md _(OPEN: Gate 0 di design.md ada; konfirmasi pemilik belum)_
- [ ] 0.2 Owner confirms load profile (FRD §1.4 "10 req/s puncak ×10") [VERIFY] and CI provider (workflow path) [VERIFY] _(OPEN: menunggu pemilik)_
- [ ] 0.3 Host tools installed or CI runner prepared: `cargo`, `flutter`, `adb`, `emulator`, `maestro`, `k6`, `apksigner`, `mitmproxy` [VERIFY] _(OPEN: mitmproxy 12.3.1 terpasang via `uv tool install mitmproxy` (`~/.local/bin/mitmdump`) tetapi N04 belum bisa dijalankan (A104); k6 v2.4.0 (~/.local/bin) dan AVD API 26 terpasang 2026-12-12; WebKit butuh paket sistem (sudo))_

## 1. CI security (SEC-39)
- [x] 1.1 TEST `scripts/checks/hardening-release-N01.sh` (planted secret fails): fail, then add secret-scan job _(Verified 2026-12-11 on 23d1e02: N01 menolak rahasia tertanam, bersih lulus (scan_secrets.py))_
- [x] 1.2 TEST `hardening-release-N02.sh` with `tools/fixtures/bad-deps/`: fail, then add `cargo deny` config `deny.toml` _(Verified 2026-12-11 on 23d1e02: N02 cargo deny menolak openssl di tools/fixtures/bad-deps)_
- [x] 1.3 TEST `hardening-release-C01.sh` (clean tree green): fail, then wire `cargo audit`, `npm audit`, `flutter pub outdated`, SAST _(Verified 2026-12-11 on 23d1e02: C01 pohon bersih lulus: scan, cargo deny/audit, npm audit; flutter pub outdated informatif; SAST lokal = scan_secrets.py, Semgrep/gitleaks hanya di security.yml (A99))_

## 2. Flutter hardening (SEC-40)
- [ ] 2.0 Ikon peluncur kedua APK dari `design-system/daridanke/logo/daridanke-app-icon.svg` (adaptive icon Android, semua densitas) dan layar pembuka dari logo susun; wordmark diubah menjadi kurva sebelum rilis Play Store. Logo dan mockup disetujui pemilik 2026-12-02. _(Verified 2026-12-12 on f20911b: adaptive icon (background `#065F46`, foreground vector pin, monochrome) di `mobile-buyer` dan `mobile-seller`, PNG bawaan Flutter dihapus (minSdk 26); `aapt2 compile` ok, `flutter analyze` bersih + `flutter test` 159/131 lulus. Layar pembuka dari logo susun dan konversi wordmark ke kurva belum; render pada perangkat belum diverifikasi sampai APK dibangun.); Verified 2026-12-12 on 96ff657: layar pembuka native (mark logo di `launch_background`, kedua app) dibangun dan lulus aapt2; terlihat hanya di API < 31 (API 35 memakai splash sistem dengan adaptive icon, tertangkap di emulator). Belum: layar pembuka dari logo susun dan wordmark ke kurva (font Inter 800 pada logo tidak ada di aset, mengubah desain yang disetujui: keputusan pemilik))_
- [x] 2.1 TEST `hardening-release-C06.sh` (manifest flags, minSdk 26, R8, obfuscation): fail, then configure both `android/app/build.gradle`, `AndroidManifest.xml`, `network_security_config.xml` _(Verified 2026-12-11 on 23d1e02: C06 sumber (manifest, minSdk 26, R8, FLAG_SECURE, obfuscate di workflow) lulus; mode artefak aapt2 belum dijalankan (tanpa AAB); network_security_config tidak dibuat (A98))_
- [x] 2.2 TEST SPKI pinning unit in `mobile-buyer/test/core/cert_pinning_test.dart` and `mobile-seller/test/core/cert_pinning_test.dart`: fail, then implement `cert_pinning.dart`; add `insecure_connection_notice` _(Verified 2026-12-11 on 23d1e02: cert_pinning_test.dart 6 tes per aplikasi lulus; insecure_connection_notice ada; flutter analyze bersih)_
- [x] 2.3 TEST `hardening-release-C21.sh` (FLAG_SECURE on PIN/KYC): fail, then implement via platform channel _(Verified 2026-12-12 on 16bbcbd: `scripts/checks/hardening-release-C21.sh` lulus 2x pada jendela seller (`fl=... SECURE`) setelah wizard KYC terbuka; kontrol negatif gagal bila seller tidak di depan. Bug skrip (SIGPIPE `grep -q` + pipefail) diperbaiki. Layar PIN pembeli belum diukur lewat dumpsys; tercakup tes unit; Verified 2026-12-12 on 96ff657: sisi pembeli juga, layar PIN `SECURE` di `dumpsys window` via `scripts/e2e-secure-screens.sh` (seller dan buyer, OK))_
- [x] 2.4 TEST `hardening-release-N05.sh` (keystore in git): fail, then add `.gitignore` rules and pre-commit/CI check _(Verified 2026-12-11 on 23d1e02: N05 keystore/key.properties di git ditolak; .gitignore dan scan CI)_

## 3. Cross-module acceptance (backend + API)
- [x] 3.1 Generate `e2e/fixtures/frd-routes.json`, `rbac-matrix.json`, `openapi/error_codes.json` generators; TEST `hardening-release-C03.spec.ts`: fail, then fix gaps _(Verified 2026-12-11 on 23d1e02: C03 lulus (125 rute FRD, gen_frd_routes.py); error_codes.json (54) + mapper --check; rbac-matrix dibangkitkan dari OpenAPI saat tes, bukan berkas (A88))_
- [x] 3.2 TEST `hardening-release-C04.spec.ts` + `M01`, `M02`, `N03`, `M03`, `M04`, `M05` (matrix and token isolation): fail, then fix gaps in extractors _(Verified 2026-12-11 on 23d1e02: C04 (300+ sel), N03, M01-M05 lulus 12/12 dua kali; kode berbeda dari teks spesifikasi (A88-A90))_
- [x] 3.3 TEST exhaustive state machine in `backend/tests/state_machine_props.rs` (domain vs DB trigger, includes T21) and `hardening-release-N08.spec.ts`: fail, then fix mismatches _(Verified 2026-12-11 on 23d1e02: foundation_order_trigger e03 (169 pasangan domain vs trigger) + N08 lulus)_
- [x] 3.4 TEST concurrency `hardening-release-E01.spec.ts`, `E02`, `N07`: fail, then fix races _(Verified 2026-12-11 on 23d1e02: E01, E02, N07 lulus)_
- [x] 3.5 TEST worker clock matrix in `backend/tests/worker_clock.rs`: fail, then fix handlers _(Verified 2026-12-11 on 23d1e02: worker_clock.rs lulus (hanya jalur skip handler; lihat dod))_
- [x] 3.6 TEST `sessions:revoke-all` in `backend/tests/revoke_all.rs` and `hardening-release-C15.spec.ts`: fail, then implement CLI and `auth_min_iat` check _(Verified 2026-12-11 on 23d1e02: revoke_all.rs 3 tes + C15 lulus)_
- [x] 3.7 TEST Redis-down behaviour in `hardening-release-E08.spec.ts`: fail, then fix degradation paths _(Verified 2026-12-11 on 23d1e02: E08 lulus (discovery dari DB, OTP 429 RATE_LIMITED))_
- [x] 3.8 TEST error-code mappers `hardening-release-C17.sh` and `N06.sh` (Dart in both apps, TS): fail, then complete mappers _(Verified 2026-12-11 on 23d1e02: C17 dan N06 lulus)_

## 4. NFR verification
- [x] 4.1 `infra/seed/stores_5000.sql` + k6 scripts `tools/k6/*.js`; TEST `hardening-release-E06.sh`: fail, then tune queries/indexes if over budget _(Verified 2026-12-12 on 96ff657: E06 `RUN_K6=1` lulus untuk discovery/config/categories pada 5.000 toko (p95 7,63/6,74/3,17 ms) dan checkout via `infra/k6/run-checkout.sh` (p95 keranjang 57,4 ms, quote 90,5 ms, order 84,2 ms < 500; 270/270 checks; pada DB 1 toko, bukan 5.000). `infra/k6/run.sh` diperbaiki; E06 kini menjalankan keduanya)_
- [x] 4.2 TEST `hardening-release-E05.sh` (two workers, two APIs) and `E07.sh` (old binary, new schema) _(Verified 2026-12-11 on de5e003 + commit tahap 2: E05 menjalankan 2 API + 2 worker proses nyata, 300 job STRIKE_DECAY semua attempts=1; E07 membangun biner dari 2 migrasi sebelumnya (git worktree), memigrasi DB dengan skema terbaru, register+login lulus; A95 selesai kecuali verifikasi staging)_
- [x] 4.3 TEST `hardening-release-E09.sh` (`/metrics` series, `promtool check rules`): fail, then add alert rules `infra/alerts.yml` _(Verified 2026-12-11 on 23d1e02: E09 lulus via docker prom/prometheus (promtool); alerts di infra/prometheus/alerts.yml)_
- [ ] 4.4 Add Firefox and WebKit projects to `e2e/playwright.config.ts`; TEST `hardening-release-C08.spec.ts` _(OPEN: Verified 2026-12-12 on bf01fa6: project firefox 3/3 lulus 2x; WebKit gagal di host karena paket sistem (sudo, A100), jalan di CI --with-deps)_
- [x] 4.5 TEST `hardening-release-C09.spec.ts` (axe via `@axe-core/playwright`) and `C19.sh` (tap target guideline) _(Verified 2026-12-11 on 23d1e02: C09 axe lulus (5 halaman); C19 lulus)_
- [x] 4.6 TEST format suites `hardening-release-C10.sh` across `backend`, `web`, both apps _(Verified 2026-12-11 on 23d1e02: C10 lulus (Rust, TS, Dart))_
- [x] 4.7 TEST `hardening-release-C16.sh` test inventory; `E10.sh` restore drill script `scripts/restore-drill.sh` _(Verified 2026-12-11 on 23d1e02: C16 dan E10 lulus)_

## 5. Operations and release
- [x] 5.1 TEST `hardening-release-C02.sh` migrations twice on PG16+PostGIS3: fail, then fix _(Verified 2026-12-11 on 23d1e02: C02 lulus (migrasi dua kali, skema identik))_
- [ ] 5.2 CI workflow: build both AAB with separate CI secrets; TEST `hardening-release-C12.sh`, `C05.sh` _(OPEN: workflow ditulis, C12 statis lulus; C05 selftest/AAB butuh keystore CI)_
- [x] 5.3 `scripts/check-golive.sh` (TEST `C13.sh`), runbooks `docs/runbooks/{wa-down,db-failover,settings-rollback,mass-session-revoke}.md`, `scripts/check-runbooks.sh` (TEST `C20.sh`) _(Verified 2026-12-11 on 23d1e02: C13 dan C20 lulus; runbook 4 berkas)_
- [x] 5.4 `scripts/check-traceability.sh` (TEST `C14.sh`) against `openspec/frd-traceability.md` _(Verified 2026-12-11 on 23d1e02: C14 lulus; 204 baris tanpa planned)_
- [x] 5.5 Document implementation order (FRD §8.5) in `docs/implementation-order.md` _(Verified 2026-12-11 on 23d1e02: docs/implementation-order.md)_

## 6. After code
- [x] 6.1 Docs updated: `docs/ci.md`, `docs/nfr-budgets.md`; contracts regenerated _(Verified 2026-12-11 on 23d1e02: docs/ci.md dan docs/nfr-budgets.md; openapi dan klien Dart diregenerasi/diperiksa tanpa selisih)_

## 7. Test data
- [x] 7.1 `e2e/fixtures/world.ts`, `tools/fixtures/bad-deps/`, backup fixture for restore drill _(Verified 2026-12-11 on de5e003 + commit tahap 2: world.ts + world.spec.ts lulus; tools/fixtures/backup/restore_seed.sql dipakai E10 (lulus); bad-deps sudah ada. Matriks C04/M0x tetap memakai fixture orders.ts yang dipakai world.ts)_

## 8. E2E (Playwright)
- [x] 8.1 `e2e/tests/hardening-release/*.spec.ts`: C03, C04, C08, C09, C15, N03, N07, N08, E01, E02, E08, M01–M05 _(Verified 2026-12-11 on 23d1e02: api.spec.ts 12, global.spec.ts 2, web.spec.ts + browsers.spec.ts (chromium 4, firefox 3))_
- [x] 8.2 Run twice: `npx playwright test e2e/tests/hardening-release` green _(Verified 2026-12-11 on de5e003 + commit tahap 2: dua kali, --workers=1 --no-deps per project: api 13, api-global 2, chromium 4 lulus; firefox 3 lulus (run kedua); webkit di luar scope A100; diulang 2026-12-12 on 09608b6 (setelah rebase ke develop): global.spec 2/2 dua kali (project api-global), web.spec 1/1 dua kali (chromium); `STUB_PORT=9101` karena 9100 dipakai proses dartdev lain)_

## 8m. Mobile (Maestro)
- [x] 8m.1 Ids `offline_banner`, `discovery_list`, `insecure_connection_notice` present in both apps before flows _(Verified 2026-12-12 on bf01fa6: `offline_banner` dan `insecure_connection_notice` ada di kedua app (`lib/core/widgets`), `discovery_list` di `home_page.dart` buyer (seller tidak punya discovery); dipakai flow C11 dan tes widget `offline_cache_test`, `cert_pinning_test`)_
- [x] 8m.2 Debug APKs build (TODO(verify) `flutter build apk --debug --flavor dev` in each app) _(Verified 2026-12-12 on 16bbcbd: kedua APK dev dibangun ulang)_
- [ ] 8m.3 `.maestro/flows/hardening-release/` flows C11, C18, N04, clean state each _(Sebagian, Verified 2026-12-12 on 16bbcbd: C11 (`.maestro/flows/hardening-release/hardening-release-C11.yaml`) dan langkah C21 ditulis dan lulus 2x. C18 ditulis (`hardening-release-C18.yaml`, tag `hardening-release-api26`) dan lulus 2x di AVD `daridanke_api26` (API 26, google_apis x86_64; tanpa FATAL EXCEPTION di logcat; cold start median buyer 2553 ms, seller 2607 ms). N04 ditunda: lihat A104 di frd-review.md, butuh keputusan pemilik soal trust CA proxy di flavor dev)_
- [ ] 8m.4 Run twice on emulators (API 26 and latest): `maestro test --include-tags=hardening-release .maestro/` green _(Sebagian: C11 lulus 2x di API 35 dan C18 lulus 2x di API 26; N04 belum ada, jadi `--include-tags=hardening-release` penuh belum hijau)_

## 9. Local gate
- [x] 9.1 Full backend + web + Flutter suites, all `scripts/checks/*.sh`, lint, type-check, migration check, contract check _(Verified 2026-12-12 on bf01fa6, berurutan: `cargo fmt --check` dan `clippy -D warnings` bersih; `cargo test --workspace` 486 lulus, 0 gagal; `cargo sqlx prepare --check --workspace` ok; `openapi/openapi.json` identik dengan hasil regenerasi; web lint/check (0 error) dan vitest 195/195; Flutter analyze bersih + test 159 (buyer) dan 131 (seller), `gen_dart_api.py --check` ok; semua `scripts/checks/hardening-release-*.sh`: 21 OK, 4 SKIP (C05 butuh APK/AAB rilis CI; C07, C21, E06 butuh emulator/`RUN_K6=1`, dibuktikan terpisah di sesi ini); traceability, inventaris uji dan `openspec validate --all --strict` lulus. Playwright penuh 425 lulus (2026-12-12, sebelumnya))_

## 10. Deploy
- [ ] 10.1 At the owner's go; run `check-golive.sh` on staging; resolve every `NEEDS-HUMAN` item _(OPEN: aksi pemilik)_
- [ ] 10.2 Release AAB with CI-held `buyer.jks` and `seller.jks`; Play internal track _(OPEN: aksi pemilik (keystore CI))_

## 11. Definition of Done
- [ ] 11.1 openspec/definition-of-done.md passes with evidence for the whole product _(OPEN: lihat dod.md)_
