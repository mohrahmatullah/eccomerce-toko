## 0. Gate 0
- [x] 0.1 Gate 0 decisions complete in design.md
  - Verified 2026-12-11 on e22a4be: design.md memuat aktor, API, galat, halaman, skenario; bagian Open questions: None
- [x] 0.2 `PLAY_STORE_SELLER_URL` supplied by owner
  - Decided 2026-12-12 (A65): v1 memakai GitHub Releases (repo publik), bukan Play Store; URL di `docs/seller-workspace.md`. Aset APK bertanda tangan baru ada setelah rilis (9.2); sebelum itu tautan belum menyala.

## 1. Data model and migration
- [x] 1.1 TEST `notification_reads` migration on fresh DB in `backend/tests/migrations_notif_reads.rs`: fail, then implement migration
  - Verified 2026-12-11 on e22a4be: `cargo test --test seller_workspace_api` 4/4 hijau (`notification_reads_migration_shape`) + `--test migrations_notifications` 6/6, DB baru; tes digabung di berkas ini, bukan `migrations_notif_reads.rs`

## 2. Backend API
- [x] 2.1 TEST dashboard aggregates (formula in design.md, store timezone) in `backend/tests/seller_dashboard.rs`: fail, then implement `routes/seller/dashboard.rs`
  - Verified 2026-12-11 on e22a4be: `seller_workspace_api` 4/4 hijau (`dashboard_metrics_period_and_isolation`, `dashboard_pending_store_has_status_and_zero_metrics`); berkas digabung, bukan `seller_dashboard.rs`
- [x] 2.2 TEST `period` validation and `store_id` ignored in `backend/tests/seller_dashboard_validation.rs`: fail, then implement
  - Verified 2026-12-11 on e22a4be: `dashboard_metrics_period_and_isolation` hijau (period valid/tidak valid, `store_id` toko lain diabaikan); digabung di `seller_workspace_api.rs`
- [x] 2.3 TEST notifications list/read + IDOR 404 in `backend/tests/seller_notifications.rs`: fail, then implement `routes/seller/notifications.rs`
  - Verified 2026-12-11 on e22a4be: `notifications_list_read_idor_and_roles` hijau (IDOR 404, tidak berubah) + `notifications_api` 11/11; digabung, bukan `seller_notifications.rs`
- [x] 2.4 TEST role refusal matrix for the new routes in `backend/tests/seller_role_guard.rs`: fail, then confirm `AuthSeller`
  - Verified 2026-12-11 on e22a4be: `notifications_list_read_idor_and_roles` hijau (matriks peran) + `cargo run -p api -- lint:routes` OK; digabung, bukan `seller_role_guard.rs`

## 3. Web (SvelteKit)
- [x] 3.0 Pasang logo dari `design-system/daridanke/logo/` (header, favicon dari `daridanke-mark.svg`, manifest PWA dari `daridanke-app-icon.svg`) di `web/static/` dan `web/src/lib/components/common/Logo.svelte`; periksa kontras logo di latar terang dan gelap.
  - Verified 2026-12-11 on 2fc6b1c: `src/lib/components/common/logo.test.ts` 6 tes lulus (wordmark terang >= 4.5:1 di `#FFFFFF`/`#F6F9F7`, pin >= 3:1, varian putih di pelat `#064E3B` >= 4.5:1, berkas statis memakai warna yang diuji, ikon manifest ada). Temuan nyata: favicon masih logo scaffold Svelte dan manifest hanya ditautkan dari landing; kini ikon `icons/mark.svg`, `manifest`, `theme-color` dari layout root. `Logo.svelte` mendapat `tone="dark"` (`/logo-white.svg`, salinan `daridanke-logo-white.svg`). Latar gelap langsung untuk logo hijau (3.1:1 untuk pin, 1.8:1 untuk teks) tidak dipakai di web; web tidak punya tema gelap, jadi varian putih berpelat dipakai bila perlu.
- [x] 3.1 TEST landing sections, CTA, meta/OG in `web/src/routes/page.test.ts`: fail, then implement `+page.svelte` (prerender) with Tailwind tokens
  - Verified 2026-12-11 on e22a4be: `npm run test` 25 berkas/131 tes hijau (`src/routes/page.test.ts`); E2E web C01/E06 hijau
- [x] 3.2 TEST stats section hides on failure in `web/src/lib/components/StatTile.test.ts`: fail, then implement
  - Verified 2026-12-11 on e22a4be: `npm run test` hijau (`src/lib/components/landing/StatTile.test.ts`); E2E E01 hijau
- [x] 3.3 TEST service worker cache strategy in `web/static/sw.test.ts`; implement `sw.js`, `manifest.webmanifest`
  - Verified 2026-12-11 on e22a4be: `npm run test` hijau (`src/lib/sw.test.ts`, bukan `static/sw.test.ts`); E2E C09/E02 hijau
- [x] 3.4 `(seller)/seller/login`, `forgot` pages (UI over auth endpoints), tests `login.test.ts`, `forgot.test.ts`
  - Verified 2026-12-11 on 2fc6b1c: `login/login.test.ts` (5 tes: sukses, `next` internal, `next` eksternal ditolak, OTP perangkat baru, kredensial salah) dan `forgot/forgot.test.ts` (3 tes) lulus; `npm run test` 43 berkas/195 tes
- [x] 3.5 `(seller)/seller/(app)/dashboard` page and `notifications` page (+ Web Push subscribe UI, local sound setting), tests `dashboard.test.ts`, `notifications.test.ts`
  - Verified 2026-12-11 on e22a4be: `npm run test` hijau (`seller/dashboard/page.test.ts`, `seller/notifications/page.test.ts`); E2E C02-C04 hijau
- [x] 3.6 Bundle-size budget check for landing (`web/scripts/check-budget.mjs`) wired in lint
  - Verified 2026-12-11 on e22a4be: `npm run lint` menjalankan budget: landing 51.4 KB gzip dari batas 120 KB

## 4. Mobile (Flutter, mobile-seller)
- [x] 4.1 TEST landing screen widget in `mobile-seller/test/features/landing/landing_test.dart`: fail, then implement `features/landing`
  - Verified 2026-12-11 on e22a4be: `flutter test` mobile-seller 113 tes hijau, `flutter analyze` bersih (`test/features/landing`)
- [x] 4.2 TEST dashboard repository/widget in `mobile-seller/test/features/dashboard/dashboard_test.dart`: fail, then implement
  - Verified 2026-12-11 on e22a4be: `flutter test` mobile-seller 113 hijau (`test/features/dashboard`)
- [x] 4.3 TEST notifications list + sound setting persistence in `mobile-seller/test/features/notifications/notifications_test.dart`: fail, then implement
  - Verified 2026-12-11 on e22a4be: `flutter test` mobile-seller 113 hijau (`test/features/notifications`)

## 5. After code
- [x] 5.1 Regenerate `openapi/openapi.json`, TS types, Dart client; docs `docs/seller-workspace.md`
  - Verified 2026-12-11 on e22a4be: `cargo run -p api -- openapi` identik dengan `openapi/openapi.json`; `gen_dart_api.py --check` exit 0; `docs/seller-workspace.md` ada. Tipe TS (`schema.d.ts`) tidak dicek ulang

## 6. Test data
- [x] 6.1 `e2e/fixtures/seller-workspace.ts` (sellers, stores, orders, outbox, strike, stats mock, network emulation)
  - Verified 2026-12-11 on e22a4be: `e2e/fixtures/seller-workspace.ts` ada dan dipakai spec yang hijau

## 7. E2E (Playwright)
- [x] 7.1 `e2e/tests/seller-landing-dashboard/*.spec.ts`: C01–C05, C09, N01–N05, E01–E06, M01–M04
  - Verified 2026-12-11 on e22a4be: `api.spec.ts` + `web.spec.ts` = 20 tes (C01-C05, C09, N01-N05, E01-E06, M01-M04) ada dan hijau
- [x] 7.2 Run twice: `npx playwright test e2e/tests/seller-landing-dashboard` green
  - Verified 2026-12-11 on e22a4be: `npx playwright test seller-landing-dashboard --no-deps --workers=1`: 20 passed (20.1 s) dan 20 passed (19.8 s)

## 7m. Mobile (Maestro)
- [x] 7m.1 Add `Semantics(identifier:)` ids from design.md › Screens before writing flows
  - Verified 2026-12-11 on e22a4be: id (`landing_hero`, `landing_cta_*`, `dashboard_*`, `notif_*`) ada di `mobile-seller/lib/features`; kecocokan penuh dengan design.md tidak dibandingkan
- [x] 7m.2 `(cd mobile-seller && flutter build apk --debug --flavor dev)` succeeds (TODO(verify) command)
  - Verified 2026-12-12 on 16bbcbd: `flutter build apk --debug --flavor dev --dart-define=API_BASE_URL=http://10.0.2.2:8080/api/v1` ok (tanpa define app berhenti di spinner).
- [x] 7m.3 `.maestro/flows/seller-landing-dashboard/seller-landing-dashboard-C06.yaml`, `-C07`, `-C08`, clean state each
  - Verified 2026-12-12 on 16bbcbd: tiga flow ada dan lulus di emulator (`launchApp: clearState: true`).
- [x] 7m.4 Run twice on emulator: `maestro test --include-tags=seller-landing-dashboard .maestro/` green
  - Verified 2026-12-12 on 16bbcbd: lewat `scripts/e2e-workspace.sh C06|C07|C08` (menyemai akun/data) dua putaran berturut-turut, 6/6 exit 0. `include-tags` polos tanpa penyemaian gagal (butuh seed).

## 8. Local gate
- [x] 8.1 Full backend + web + Flutter suites, lint, type-check, migration check, contracts check
  - Verified 2026-12-11 on c4ebbfe: `cargo test --workspace -j 2` 97 suite, 486 lulus, 0 gagal; `cargo fmt --check` + `cargo clippy --workspace --all-targets -D warnings` bersih; web `npm run test` 195 lulus, `npm run lint` (prettier+eslint+budget 52.1 KB) bersih, `npm run check` 0 error; Flutter analyze bersih dan test buyer 159 / seller 131 lulus; openapi regenerasi identik, `gen_dart_api.py --check` exit 0, `cargo sqlx prepare --check --workspace` OK (kueri runtime), migrasi diuji pada DB bersih lewat suite backend. Playwright penuh (`npx playwright test` seluruh proyek) TIDAK dijalankan di tahap ini.

## 9. Deploy
- [ ] 9.1 At the owner's go
  - Open: deploy hanya atas go pemilik.
  - 2026-12-12: persiapan siap (`web/Dockerfile`, `infra/prod/`, `scripts/smoke-deploy.sh`, `docs/deploy-seller.md`); image web terbukti terbangun dan melayani `/` 200 secara lokal. Compose prod hanya divalidasi sintaks, belum dijalankan; belum ada server, domain, S3, dan GO pemilik.
- [ ] 9.2 Release AAB with CI-held `seller.jks`; Play internal track at the owner's go
  - 2026-12-12 (A65): jalur v1 = APK bertanda tangan ke GitHub Releases lewat `.github/workflows/release-seller-apk.yml` (hanya divalidasi statis: YAML, scan_secrets, C12, C06; belum dijalankan). Sisa pemilik: `seller.jks` + secret + `API_BASE_URL`/`SPKI_PINS` (butuh deploy 9.1) + GO. Play internal track ditunda pasca-v1.
  - Open: butuh `seller.jks` dari CI dan go pemilik.

## 10. Definition of Done
- [ ] 10.1 openspec/definition-of-done.md passes with evidence
  - Open: lihat `dod.md` (B1-B4 NEEDS-HUMAN, mobile belum terverifikasi).
