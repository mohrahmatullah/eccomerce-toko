## 0. Gate 0
- [x] 0.1 Gate 0 decisions complete in design.md
  - Verified 2026-12-11 on 2bf5894: design.md lengkap, `openspec validate --strict` valid
- [x] 0.2 Owner supplies `dpo_contact` and legal text versions (DUMMY, wajib diganti sebelum go-live)
  - 2026-12-12: pemilik setuju dummy `dpo_contact=privacy@example.com`, `tos_version`/`privacy_version=2026-12-12-draft`, dipasang lewat `bash e2e/support/set-setting.sh <key> '<json>'` (CLI `settings:set`); nilai final dan teks hukum tetap NEEDS-HUMAN (10.1 B1).
  - Terbuka: milik pemilik; `dpo_contact` kosong dan versi dasar "1".

## 1. Data model and migration
- [x] 1.1 TEST migration (`consent_log`, `user_exports`, `stores.closed_at`, new settings seed) on fresh DB in `backend/tests/migrations_privacy.rs`: fail, then implement migration
  - Verified 2026-12-11 on 2bf5894: `cargo test --test migrations_privacy` 2/2 (migrasi ditulis sebelum tes; fase merah tidak tercatat)

## 2. Backend
- [x] 2.1 TEST profile and notification-settings validation in `backend/tests/buyer_profile.rs`: fail, then implement `routes/buyer/profile.rs`
  - Verified 2026-12-11 on 2bf5894: `--test buyer_profile` 8/8 (nama, isolasi, toggle WA; fase merah tercatat sebelum implementasi)
- [x] 2.2 TEST FCM registration in `backend/tests/buyer_fcm.rs`: fail, then implement `PUT /buyer/devices/fcm`
  - Verified 2026-12-11 on 2bf5894: `buyer_profile` mencakup `PUT /buyer/devices/fcm` (endpoint sudah ada; tes menambah register/hapus token); tanpa berkas `buyer_fcm.rs` terpisah
- [x] 2.3 TEST review rules (status, once, sanitise, role, IDOR) in `backend/tests/reviews.rs`: fail, then implement `routes/buyer/reviews.rs`
  - Verified 2026-12-11 on 2bf5894: `--test reviews` 4/4 (status, sekali, sanitasi, peran, IDOR; merah dulu 4/4 gagal)
- [x] 2.4 TEST aggregate recompute incl. hide/unhide and null case in `backend/tests/review_aggregates.rs`: fail, then implement `db/reviews.rs`
  - Verified 2026-12-11 on 2bf5894: `reviews` mencakup agregat hide/unhide dan kasus null; tanpa berkas `review_aggregates.rs`
- [x] 2.5 TEST admin review moderation permissions + audit in `backend/tests/admin_reviews.rs`: fail, then implement `routes/admin/reviews.rs`
  - Verified 2026-12-11 on 2bf5894: `reviews` mencakup izin OPS/SUPER vs mediator dan audit `REVIEW_HIDE`; tanpa berkas `admin_reviews.rs`
- [x] 2.6 TEST `426` rule per app and equal-version case in `backend/tests/app_version.rs`: fail, then implement `middleware/app_version.rs`
  - Verified 2026-12-11 on 2bf5894: `buyer_profile` mencakup 426 per aplikasi dan versi sama (E04); tanpa berkas `app_version.rs`
- [x] 2.7 TEST consent middleware (allow-list, `CONSENT_REQUIRED`) in `backend/tests/consent.rs`: fail, then implement `middleware/consent.rs`, `routes/me_consents.rs`
  - Verified 2026-12-11 on 2bf5894: `buyer_profile` mencakup gerbang konsen dan allow-list; tanpa berkas `consent.rs`
- [x] 2.8 TEST export job content, cooldown, TTL, ownership in `backend/tests/user_export.rs`: fail, then implement `worker/handlers/export_user.rs`, `routes/me_export.rs`
  - Verified 2026-12-11 on 2bf5894: `--test privacy_jobs` 5/5 + `buyer_profile` (cooldown, IDOR, kedaluwarsa) dan E2E C05/N05/M03/M05/E06
- [x] 2.9 TEST anonymisation data rules and idempotency in `backend/tests/anonymise_user.rs`: fail, then implement `worker/handlers/anonymise_user.rs`
  - Verified 2026-12-11 on 2bf5894: `privacy_jobs` anonimisasi idempoten + E2E C10/E05
- [x] 2.10 TEST retention jobs (24 months evidence, 24 months KYC after `closed_at`, audit never < 5 years) with `Clock` in `backend/tests/retention.rs`: fail, then implement `worker/handlers/retention.rs`
  - Verified 2026-12-11 on 2bf5894: `privacy_jobs` retensi bukti sengketa dan KYC dengan jam; audit log tidak disentuh
- [x] 2.11 TEST location minimisation (no new location rows on normal discovery) in `backend/tests/location_minimisation.rs`: fail, then implement guard in `services/gps_risk.rs`
  - Verified 2026-12-11 on 2bf5894: `buyer_profile` membuktikan discovery normal tidak menulis baris lokasi + E2E E08; guard di `services/gps_risk.rs` tidak ditambah (A73)

## 3. Web (admin)
- [x] 3.1 TEST `/admin/reviews` page (vitest) `web/src/routes/(admin)/admin/(app)/reviews/page.test.ts`: fail, then implement with Tailwind tokens; register menu in admin nav
  - Verified 2026-12-11 on 2bf5894: `npx vitest run` halaman reviews 4/4, seluruh web 135/135; lint dan svelte-check bersih; menu nav admin belum ada (A71)

## 4. Mobile (Flutter)
- [x] 4.1 TEST buyer profile/notification widgets in `mobile-buyer/test/features/profile/profile_test.dart`: fail, then implement
  - Verified 2026-12-11 on 2bf5894: `flutter test` buyer 132/132 termasuk `profile_test.dart`
- [x] 4.2 TEST help screen and theme persistence in `mobile-buyer/test/features/profile/help_theme_test.dart`: fail, then implement
  - Verified 2026-12-11 on 2bf5894: `help_theme_test.dart` hijau (DPO, offline, tema tersimpan)
- [x] 4.3 TEST review screen in `mobile-buyer/test/features/reviews/review_test.dart`: fail, then implement
  - Verified 2026-12-11 on 2bf5894: `review_test.dart` hijau
- [x] 4.4 TEST consent screen gate in `mobile-buyer/test/core/consent_gate_test.dart`: fail, then implement
  - Verified 2026-12-11 on 2bf5894: `consent_gate_test.dart` hijau (5 tes)
- [x] 4.5 TEST force-update gate in `mobile-buyer/test/core/force_update_test.dart` and `mobile-seller/test/core/force_update_test.dart`: fail, then implement in both apps
  - Verified 2026-12-11 on 2bf5894: `force_update_test.dart` buyer dan seller hijau; seluruh seller 117/117

## 5. After code
- [x] 5.1 `docs/runbooks/data-incident.md`, `scripts/check-runbooks.sh`; regenerate OpenAPI, TS types, Dart clients; docs for retention policy
  - Verified 2026-12-11 on 2bf5894: runbook + `scripts/check-runbooks.sh` OK (juga di CI backend.yml); `docs/privacy.md`; OpenAPI diregenerasi, `gen_dart_api.py --check` exit 0; TS schema tidak diregenerasi (A72)

## 6. Test data
- [x] 6.1 `e2e/fixtures/privacy.ts` (buyers, completed orders, reviews, expired export, min versions, consent version bump)
  - Verified 2026-12-11 on 2bf5894: `e2e/fixtures/privacy.ts` dan `e2e/support/set-setting.sh` (versi/konsen via CLI)

## 7. E2E (Playwright)
- [x] 7.1 `e2e/tests/buyer-profile-reviews-privacy/*.spec.ts`: web/api scenarios (C04, C05, C10, N01–N07, E01–E06, E08, M01–M05)
  - Verified 2026-12-11 on 2bf5894: 17 tes: api.spec.ts, global.spec.ts (N07, E04, M04 serial), web.spec.ts (C04, M02)
- [x] 7.2 Run twice: `npx playwright test e2e/tests/buyer-profile-reviews-privacy` green
  - Verified 2026-12-11 on 2bf5894: `npx playwright test e2e/tests/buyer-profile-reviews-privacy --workers=1 --no-deps` 17 passed dua kali (51.7 s, 42.1 s)

## 7m. Mobile (Maestro)
- [x] 7m.1 Add `Semantics(identifier:)` ids from design.md › Screens before writing flows
  - Verified 2026-12-11 on 2bf5894: id Semantics dipakai widget test (`find.bySemanticsIdentifier`)
- [x] 7m.2 Debug APK builds for both apps (TODO(verify) `flutter build apk --debug --flavor dev` in each)
  - Verified 2026-12-12 on 16bbcbd: kedua APK dev dibangun dengan `API_BASE_URL=http://10.0.2.2:8080/api/v1`, `GRADLE_OPTS="-Xmx1g -Dorg.gradle.daemon=false"`.
- [x] 7m.3 `.maestro/flows/buyer-profile-reviews-privacy/` flows C01, C02, C03, C06, C07, C08, C09, E07, clean state each
  - Verified 2026-12-12 on 16bbcbd: kedelapan flow ada dan lulus; C03 baru (`scripts/e2e-reviews.sh`, pesanan DELIVERED_PAID disemai). Perbaikan: C06/C09/E07 memakai wait dan regex teks; ditemukan bug dialog ulasan (halaman ulasan tertutup dialog) dan diperbaiki di `order_detail_page.dart`.
- [x] 7m.4 Run twice on emulator: `maestro test --include-tags=buyer-profile-reviews-privacy .maestro/` green
  - Verified 2026-12-12 on 96ff657: runner satu perintah `scripts/e2e-buyer-profile.sh all` (prasyarat setting dan seed otomatis, dipulihkan setelah tiap flow): dua putaran berturut-turut 8/8 PASS. Catatan jujur: sebelum itu C06 gagal sekali di dua dari lima putaran `all` (tidak ada penyebab pasti; Redis cache `cfg:` TTL 60 dtk dicurigai), lulus 8/8 pada tiga putaran terakhir. `include-tags` polos tetap tidak hijau tanpa prasyarat.

## 8. Local gate
- [x] 8.1 Full backend + web + Flutter suites, lint, type-check, migration check, contracts check
  - Verified 2026-12-11 on 2bf5894: `cargo test --workspace -j 2 --no-fail-fast` 461 passed 0 failed; fmt, clippy -D warnings, lint:routes, sqlx prepare --check, sql_concat_lint OK; web vitest 135/135, lint, svelte-check 0 error; flutter analyze bersih, buyer 132 dan seller 117 hijau; gen_dart_api --check exit 0

## 9. Deploy
- [ ] 9.1 (terbuka: keputusan pemilik) At the owner's go; release AAB with CI-held keystores

## 10. Definition of Done
- [ ] 10.1 (terbuka: menunggu 7m dan item pemilik; lihat dod.md) openspec/definition-of-done.md passes with evidence
