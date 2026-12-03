## 0. Gate 0
- [ ] 0.1 Gate 0 decisions complete in design.md
- [ ] 0.2 `PLAY_STORE_SELLER_URL` supplied by owner [VERIFY]

## 1. Data model and migration
- [ ] 1.1 TEST `notification_reads` migration on fresh DB in `backend/tests/migrations_notif_reads.rs`: fail, then implement migration

## 2. Backend API
- [ ] 2.1 TEST dashboard aggregates (formula in design.md, store timezone) in `backend/tests/seller_dashboard.rs`: fail, then implement `routes/seller/dashboard.rs`
- [ ] 2.2 TEST `period` validation and `store_id` ignored in `backend/tests/seller_dashboard_validation.rs`: fail, then implement
- [ ] 2.3 TEST notifications list/read + IDOR 404 in `backend/tests/seller_notifications.rs`: fail, then implement `routes/seller/notifications.rs`
- [ ] 2.4 TEST role refusal matrix for the new routes in `backend/tests/seller_role_guard.rs`: fail, then confirm `AuthSeller`

## 3. Web (SvelteKit)
- [ ] 3.0 Pasang logo dari `design-system/daridanke/logo/` (header, favicon dari `daridanke-mark.svg`, manifest PWA dari `daridanke-app-icon.svg`) di `web/static/` dan `web/src/lib/components/common/Logo.svelte`; periksa kontras logo di latar terang dan gelap.
- [ ] 3.1 TEST landing sections, CTA, meta/OG in `web/src/routes/page.test.ts`: fail, then implement `+page.svelte` (prerender) with Tailwind tokens
- [ ] 3.2 TEST stats section hides on failure in `web/src/lib/components/StatTile.test.ts`: fail, then implement
- [ ] 3.3 TEST service worker cache strategy in `web/static/sw.test.ts`; implement `sw.js`, `manifest.webmanifest`
- [ ] 3.4 `(seller)/seller/login`, `forgot` pages (UI over auth endpoints), tests `login.test.ts`, `forgot.test.ts`
- [ ] 3.5 `(seller)/seller/(app)/dashboard` page and `notifications` page (+ Web Push subscribe UI, local sound setting), tests `dashboard.test.ts`, `notifications.test.ts`
- [ ] 3.6 Bundle-size budget check for landing (`web/scripts/check-budget.mjs`) wired in lint

## 4. Mobile (Flutter, mobile-seller)
- [ ] 4.1 TEST landing screen widget in `mobile-seller/test/features/landing/landing_test.dart`: fail, then implement `features/landing`
- [ ] 4.2 TEST dashboard repository/widget in `mobile-seller/test/features/dashboard/dashboard_test.dart`: fail, then implement
- [ ] 4.3 TEST notifications list + sound setting persistence in `mobile-seller/test/features/notifications/notifications_test.dart`: fail, then implement

## 5. After code
- [ ] 5.1 Regenerate `openapi/openapi.json`, TS types, Dart client; docs `docs/seller-workspace.md`

## 6. Test data
- [ ] 6.1 `e2e/fixtures/seller-workspace.ts` (sellers, stores, orders, outbox, strike, stats mock, network emulation)

## 7. E2E (Playwright)
- [ ] 7.1 `e2e/tests/seller-landing-dashboard/*.spec.ts`: C01–C05, C09, N01–N05, E01–E06, M01–M04
- [ ] 7.2 Run twice: `npx playwright test e2e/tests/seller-landing-dashboard` green

## 7m. Mobile (Maestro)
- [ ] 7m.1 Add `Semantics(identifier:)` ids from design.md › Screens before writing flows
- [ ] 7m.2 `(cd mobile-seller && flutter build apk --debug --flavor dev)` succeeds (TODO(verify) command)
- [ ] 7m.3 `.maestro/flows/seller-landing-dashboard/seller-landing-dashboard-C06.yaml`, `-C07`, `-C08`, clean state each
- [ ] 7m.4 Run twice on emulator: `maestro test --include-tags=seller-landing-dashboard .maestro/` green

## 8. Local gate
- [ ] 8.1 Full backend + web + Flutter suites, lint, type-check, migration check, contracts check

## 9. Deploy
- [ ] 9.1 At the owner's go
- [ ] 9.2 Release AAB with CI-held `seller.jks`; Play internal track at the owner's go

## 10. Definition of Done
- [ ] 10.1 openspec/definition-of-done.md passes with evidence
