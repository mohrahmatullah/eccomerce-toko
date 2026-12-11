## 0. Gate 0
- [x] 0.1 Gate 0 decisions complete in design.md (matriks menu, error table, test data)
  - Verified 2026-12-11 on ab7cbc6: design.md memuat matriks menu, tabel error, data uji (deviasi dicatat A77/A78)

## 1. Data model and migration
- [x] 1.1 TEST `announcements` migration on fresh DB in `backend/tests/migrations_admin.rs`: see it fail. Then implement migration `backend/migrations/<n>_announcements.sql`: green
  - Verified 2026-12-11 on ab7cbc6: `admin_console_api::announcements_table_enforces_its_constraints` lulus; migrasi 0031 ditulis sebelum run merah pertama (test-first tidak terbukti)
- [x] 1.2 TEST audit append-only (`UPDATE`/`DELETE` on `admin_audit_logs` refused) in `backend/tests/audit_append_only.rs`: see it fail. Then verify/apply `REVOKE`: green
  - Verified 2026-12-11 on ab7cbc6: dicakup `foundation_append_only.rs` (UPDATE/DELETE `admin_audit_logs` ditolak lewat `SET ROLE daridanke_app`), lulus pada `cargo test --workspace`

## 2. Backend API
- [x] 2.1 TEST settings registry validation (rentang §4.0, tipe) in `backend/crates/domain/tests/settings_schema.rs`: fail, then implement `settings_schema.rs`
  - Verified 2026-12-11 on ab7cbc6: dicakup `foundation_settings.rs` + `domain::settings_schema`; lulus
- [x] 2.2 TEST `PUT /admin/settings/{key}`: range, `expected_updated_at`, history, cache invalidation in `backend/tests/admin_settings.rs`: fail, then implement `routes/admin/settings.rs`
  - Verified 2026-12-11 on ab7cbc6: `put_setting_validates_checks_version_and_writes_history_and_audit` lulus
- [x] 2.3 TEST rollback and no-history 404 in `backend/tests/admin_settings_rollback.rs`: fail, then implement
  - Verified 2026-12-11 on ab7cbc6: `rollback_restores_previous_value_and_refuses_without_history` lulus
- [x] 2.4 TEST re-auth token (TTL, binding to admin and jti) in `backend/tests/admin_reauth.rs`: fail, then implement `POST /admin/auth/reauth` and extractor
  - Verified 2026-12-11 on ab7cbc6: re-auth memakai mekanisme password yang ada (A77); diuji di `put_setting_...` dan e2e N03/N04; token `X-Reauth-Token` tidak dibuat
- [x] 2.5 TEST CSRF and sub-role extractor matrix (`AuthAdmin(perm)`) in `backend/tests/admin_rbac.rs`: fail, then implement `middleware/csrf.rs`, permissions table
  - Verified 2026-12-11 on ab7cbc6: `csrf_audience_and_unauthenticated_are_refused_before_any_change` + matriks `domain::permissions` 15 izin lulus
- [x] 2.6 TEST dashboard summary query set in `backend/tests/admin_dashboard.rs`: fail, then implement `routes/admin/dashboard.rs`
  - Verified 2026-12-11 on ab7cbc6: `dashboard_summary_counts_match_seed_and_audience_is_checked` lulus
- [x] 2.7 TEST buyers list/detail/actions + audit rows in `backend/tests/admin_buyers.rs`: fail, then implement `routes/admin/users.rs`
  - Verified 2026-12-11 on ab7cbc6: `buyers_list_detail_and_status_actions_are_audited` lulus
- [x] 2.8 TEST admin accounts incl. last SUPER_ADMIN guard in `backend/tests/admin_admins.rs`: fail, then implement `routes/admin/admins.rs`
  - Verified 2026-12-11 on ab7cbc6: `admin_accounts_lifecycle_and_last_super_guard` lulus
- [x] 2.9 TEST audit list/CSV in `backend/tests/admin_audit.rs`: fail, then implement `routes/admin/audit.rs`
  - Verified 2026-12-11 on ab7cbc6: `audit_log_list_filter_csv_and_super_only` lulus
- [x] 2.10 TEST announcements CRUD + public active filter in `backend/tests/announcements.rs`: fail, then implement routes
  - Verified 2026-12-11 on ab7cbc6: `announcements_crud_validation_and_public_active_filter` lulus
- [x] 2.11 TEST CSV writer escaping in `backend/crates/domain/tests/csv_escape.rs` and report endpoints in `backend/tests/admin_reports.rs`: fail, then implement `routes/admin/reports.rs`
  - Verified 2026-12-11 on ab7cbc6: `domain::csv_escape` 5 tes + `report_csv_downloads_escape_formulas_and_are_role_gated` lulus

## 3. Web (SvelteKit)
- [x] 3.0 TEST komponen `DataTable` di `web/src/lib/components/ui/DataTable.test.ts` (header lengket, urut, baris 52 px dari token `--table-row-height`, angka rata kanan, status titik+teks, kolom sisa waktu, pilihan massal, paginasi): see it fail. Then implement `web/src/lib/components/ui/DataTable.svelte` sesuai mockup `design-system/daridanke/mockups.html` bagian Web Admin: green. Dipakai ulang oleh tabel pesanan, toko, sengketa, dan log WA.
  - Verified 2026-12-11 on ab7cbc6: `DataTable.test.ts` 4 tes lulus (vitest 171 lulus)
- [x] 3.1 TEST nav registry per sub-role (vitest) in `web/src/lib/nav.test.ts`: fail, then implement `web/src/lib/nav.ts` and `(admin)/admin/(app)/+layout.svelte`
  - Verified 2026-12-11 on ab7cbc6: `nav.test.ts` lulus; shell `(app)/+layout.svelte`
- [x] 3.2 TEST `hooks.server.ts` CSP nonce + CSRF in `web/src/hooks.server.test.ts`: fail, then implement
  - Verified 2026-12-11 on ab7cbc6: `hooks.server.test.ts` lulus; CSP nonce; CSRF ditegakkan di extractor API
- [x] 3.3 Pages: dashboard, buyers, settings (with `ReauthModal`), admins, audit, reports, announcements; Tailwind tokens only, states hover/focus/disabled/error. Each page task has its vitest component test named `web/src/routes/(admin)/admin/(app)/<page>/page.test.ts`
  - Verified 2026-12-11 on ab7cbc6: 7 halaman + `page.test.ts` masing-masing lulus; lint, svelte-check 0 error
- [x] 3.4 Login/MFA page UI calling auth endpoints from `auth-rbac-isolation`
  - Verified 2026-12-11 on ab7cbc6: halaman login/MFA sudah ada dari auth-rbac-isolation; e2e M05/M08 dan web admin lulus

## 4. After code
- [x] 4.1 Regenerate `openapi/openapi.json` and `web/src/lib/api/types.ts`; document permission matrix in `docs/admin-permissions.md`
  - Verified 2026-12-11 on ab7cbc6: openapi diregenerasi (diff bersih), `gen_dart_api.py` dijalankan, `docs/admin-permissions.md` ditulis; `schema.d.ts` tidak diregenerasi (A86)

## 5. Test data
- [x] 5.1 `e2e/fixtures/admin.ts` (admin per sub-role, TOTP helper, unique buyers/orders/settings); seeds owned per scenario
  - Verified 2026-12-11 on ab7cbc6: `e2e/fixtures/admin.ts`

## 6. E2E (Playwright)
- [x] 6.1 `e2e/tests/admin-console/*.spec.ts`: C01–C09, N01–N06, E01–E05, M01–M06; locators by role/label/text/`data-testid`
  - Verified 2026-12-11 on ab7cbc6: `e2e/tests/admin-console/{api,global,web}.spec.ts`: 20 tes; E02 tidak ada di E2E (A87, dicakup tes integrasi)
- [x] 6.2 Run twice: `npx playwright test e2e/tests/admin-console` green
  - Verified 2026-12-11 on ab7cbc6: `npx playwright test e2e/tests/admin-console --workers=1 --no-deps`: 20 passed dua kali (39.6 s, 22.1 s)

## 7. Local gate
- [x] 7.1 Full backend + web suites, lint, type-check, `cargo sqlx prepare --check`, OpenAPI diff
  - Verified 2026-12-11 on ab7cbc6: cargo test --workspace 478 lulus (satu run: 8 gagal akibat EOF koneksi DB saat setup, lulus saat diulang); fmt, clippy -D warnings, `sqlx prepare --check`, openapi tanpa diff; web lint, svelte-check 0 error, vitest 171

## 8. Deploy
- [ ] 8.1 At the owner's go (OPEN: deploy milik pemilik)

## 9. Definition of Done
- [ ] 9.1 openspec/definition-of-done.md passes with evidence (A5m/A6m N/A: no mobile screens) (OPEN: menunggu review dan deploy pemilik)
