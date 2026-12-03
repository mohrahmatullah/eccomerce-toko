## 0. Gate 0
- [ ] 0.1 Gate 0 decisions complete in design.md
- [ ] 0.2 Owner supplies `dpo_contact` and legal text versions [VERIFY]

## 1. Data model and migration
- [ ] 1.1 TEST migration (`consent_log`, `user_exports`, `stores.closed_at`, new settings seed) on fresh DB in `backend/tests/migrations_privacy.rs`: fail, then implement migration

## 2. Backend
- [ ] 2.1 TEST profile and notification-settings validation in `backend/tests/buyer_profile.rs`: fail, then implement `routes/buyer/profile.rs`
- [ ] 2.2 TEST FCM registration in `backend/tests/buyer_fcm.rs`: fail, then implement `PUT /buyer/devices/fcm`
- [ ] 2.3 TEST review rules (status, once, sanitise, role, IDOR) in `backend/tests/reviews.rs`: fail, then implement `routes/buyer/reviews.rs`
- [ ] 2.4 TEST aggregate recompute incl. hide/unhide and null case in `backend/tests/review_aggregates.rs`: fail, then implement `db/reviews.rs`
- [ ] 2.5 TEST admin review moderation permissions + audit in `backend/tests/admin_reviews.rs`: fail, then implement `routes/admin/reviews.rs`
- [ ] 2.6 TEST `426` rule per app and equal-version case in `backend/tests/app_version.rs`: fail, then implement `middleware/app_version.rs`
- [ ] 2.7 TEST consent middleware (allow-list, `CONSENT_REQUIRED`) in `backend/tests/consent.rs`: fail, then implement `middleware/consent.rs`, `routes/me_consents.rs`
- [ ] 2.8 TEST export job content, cooldown, TTL, ownership in `backend/tests/user_export.rs`: fail, then implement `worker/handlers/export_user.rs`, `routes/me_export.rs`
- [ ] 2.9 TEST anonymisation data rules and idempotency in `backend/tests/anonymise_user.rs`: fail, then implement `worker/handlers/anonymise_user.rs`
- [ ] 2.10 TEST retention jobs (24 months evidence, 24 months KYC after `closed_at`, audit never < 5 years) with `Clock` in `backend/tests/retention.rs`: fail, then implement `worker/handlers/retention.rs`
- [ ] 2.11 TEST location minimisation (no new location rows on normal discovery) in `backend/tests/location_minimisation.rs`: fail, then implement guard in `services/gps_risk.rs`

## 3. Web (admin)
- [ ] 3.1 TEST `/admin/reviews` page (vitest) `web/src/routes/(admin)/admin/(app)/reviews/page.test.ts`: fail, then implement with Tailwind tokens; register menu in admin nav

## 4. Mobile (Flutter)
- [ ] 4.1 TEST buyer profile/notification widgets in `mobile-buyer/test/features/profile/profile_test.dart`: fail, then implement
- [ ] 4.2 TEST help screen and theme persistence in `mobile-buyer/test/features/profile/help_theme_test.dart`: fail, then implement
- [ ] 4.3 TEST review screen in `mobile-buyer/test/features/reviews/review_test.dart`: fail, then implement
- [ ] 4.4 TEST consent screen gate in `mobile-buyer/test/core/consent_gate_test.dart`: fail, then implement
- [ ] 4.5 TEST force-update gate in `mobile-buyer/test/core/force_update_test.dart` and `mobile-seller/test/core/force_update_test.dart`: fail, then implement in both apps

## 5. After code
- [ ] 5.1 `docs/runbooks/data-incident.md`, `scripts/check-runbooks.sh`; regenerate OpenAPI, TS types, Dart clients; docs for retention policy

## 6. Test data
- [ ] 6.1 `e2e/fixtures/privacy.ts` (buyers, completed orders, reviews, expired export, min versions, consent version bump)

## 7. E2E (Playwright)
- [ ] 7.1 `e2e/tests/buyer-profile-reviews-privacy/*.spec.ts`: web/api scenarios (C04, C05, C10, N01–N07, E01–E06, E08, M01–M05)
- [ ] 7.2 Run twice: `npx playwright test e2e/tests/buyer-profile-reviews-privacy` green

## 7m. Mobile (Maestro)
- [ ] 7m.1 Add `Semantics(identifier:)` ids from design.md › Screens before writing flows
- [ ] 7m.2 Debug APK builds for both apps (TODO(verify) `flutter build apk --debug --flavor dev` in each)
- [ ] 7m.3 `.maestro/flows/buyer-profile-reviews-privacy/` flows C01, C02, C03, C06, C07, C08, C09, E07, clean state each
- [ ] 7m.4 Run twice on emulator: `maestro test --include-tags=buyer-profile-reviews-privacy .maestro/` green

## 8. Local gate
- [ ] 8.1 Full backend + web + Flutter suites, lint, type-check, migration check, contracts check

## 9. Deploy
- [ ] 9.1 At the owner's go; release AAB with CI-held keystores

## 10. Definition of Done
- [ ] 10.1 openspec/definition-of-done.md passes with evidence
