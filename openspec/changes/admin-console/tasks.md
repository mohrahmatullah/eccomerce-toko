## 0. Gate 0
- [ ] 0.1 Gate 0 decisions complete in design.md (matriks menu, error table, test data)

## 1. Data model and migration
- [ ] 1.1 TEST `announcements` migration on fresh DB in `backend/tests/migrations_admin.rs`: see it fail. Then implement migration `backend/migrations/<n>_announcements.sql`: green
- [ ] 1.2 TEST audit append-only (`UPDATE`/`DELETE` on `admin_audit_logs` refused) in `backend/tests/audit_append_only.rs`: see it fail. Then verify/apply `REVOKE`: green

## 2. Backend API
- [ ] 2.1 TEST settings registry validation (rentang §4.0, tipe) in `backend/crates/domain/tests/settings_schema.rs`: fail, then implement `settings_schema.rs`
- [ ] 2.2 TEST `PUT /admin/settings/{key}`: range, `expected_updated_at`, history, cache invalidation in `backend/tests/admin_settings.rs`: fail, then implement `routes/admin/settings.rs`
- [ ] 2.3 TEST rollback and no-history 404 in `backend/tests/admin_settings_rollback.rs`: fail, then implement
- [ ] 2.4 TEST re-auth token (TTL, binding to admin and jti) in `backend/tests/admin_reauth.rs`: fail, then implement `POST /admin/auth/reauth` and extractor
- [ ] 2.5 TEST CSRF and sub-role extractor matrix (`AuthAdmin(perm)`) in `backend/tests/admin_rbac.rs`: fail, then implement `middleware/csrf.rs`, permissions table
- [ ] 2.6 TEST dashboard summary query set in `backend/tests/admin_dashboard.rs`: fail, then implement `routes/admin/dashboard.rs`
- [ ] 2.7 TEST buyers list/detail/actions + audit rows in `backend/tests/admin_buyers.rs`: fail, then implement `routes/admin/users.rs`
- [ ] 2.8 TEST admin accounts incl. last SUPER_ADMIN guard in `backend/tests/admin_admins.rs`: fail, then implement `routes/admin/admins.rs`
- [ ] 2.9 TEST audit list/CSV in `backend/tests/admin_audit.rs`: fail, then implement `routes/admin/audit.rs`
- [ ] 2.10 TEST announcements CRUD + public active filter in `backend/tests/announcements.rs`: fail, then implement routes
- [ ] 2.11 TEST CSV writer escaping in `backend/crates/domain/tests/csv_escape.rs` and report endpoints in `backend/tests/admin_reports.rs`: fail, then implement `routes/admin/reports.rs`

## 3. Web (SvelteKit)
- [ ] 3.0 TEST komponen `DataTable` di `web/src/lib/components/ui/DataTable.test.ts` (header lengket, urut, baris 52 px dari token `--table-row-height`, angka rata kanan, status titik+teks, kolom sisa waktu, pilihan massal, paginasi): see it fail. Then implement `web/src/lib/components/ui/DataTable.svelte` sesuai mockup `design-system/daridanke/mockups.html` bagian Web Admin: green. Dipakai ulang oleh tabel pesanan, toko, sengketa, dan log WA.
- [ ] 3.1 TEST nav registry per sub-role (vitest) in `web/src/lib/nav.test.ts`: fail, then implement `web/src/lib/nav.ts` and `(admin)/admin/(app)/+layout.svelte`
- [ ] 3.2 TEST `hooks.server.ts` CSP nonce + CSRF in `web/src/hooks.server.test.ts`: fail, then implement
- [ ] 3.3 Pages: dashboard, buyers, settings (with `ReauthModal`), admins, audit, reports, announcements; Tailwind tokens only, states hover/focus/disabled/error. Each page task has its vitest component test named `web/src/routes/(admin)/admin/(app)/<page>/page.test.ts`
- [ ] 3.4 Login/MFA page UI calling auth endpoints from `auth-rbac-isolation`

## 4. After code
- [ ] 4.1 Regenerate `openapi/openapi.json` and `web/src/lib/api/types.ts`; document permission matrix in `docs/admin-permissions.md`

## 5. Test data
- [ ] 5.1 `e2e/fixtures/admin.ts` (admin per sub-role, TOTP helper, unique buyers/orders/settings); seeds owned per scenario

## 6. E2E (Playwright)
- [ ] 6.1 `e2e/tests/admin-console/*.spec.ts`: C01–C09, N01–N06, E01–E05, M01–M06; locators by role/label/text/`data-testid`
- [ ] 6.2 Run twice: `npx playwright test e2e/tests/admin-console` green

## 7. Local gate
- [ ] 7.1 Full backend + web suites, lint, type-check, `cargo sqlx prepare --check`, OpenAPI diff

## 8. Deploy
- [ ] 8.1 At the owner's go

## 9. Definition of Done
- [ ] 9.1 openspec/definition-of-done.md passes with evidence (A5m/A6m N/A: no mobile screens)
