## 0. Gate 0
- [x] 0.1 Gate 0 decisions lengkap di design.md; `[VERIFY]` kebutuhan re-auth keputusan mediator dikonfirmasi owner (SEC-03) _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_

## 1. Data model
- [x] 1.1 TEST migrasi tambahan (`buyer_reported_not_received`, `contest_deadline_at`, `return_status`, indeks unik sengketa aktif, constraint amount) di `backend/tests/migrations_disputes.rs`: see it fail. Tulis `migrations/00xx_disputes.sql` _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_
- [x] 1.2 TEST seed pengaturan sengketa (rentang validasi) di `backend/tests/settings_disputes.rs`. Implement _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_

## 2. Domain dan service
- [x] 2.1 TEST tabel T14/T16–T21 dan penolakan (R1 seller 403) di `backend/tests/state_machine_props.rs` (bagian sengketa): see it fail. Perluas `crates/domain/src/order_state.rs` _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_
- [x] 2.2 TEST aturan nominal dan jendela waktu di `crates/domain/tests/dispute_rules.rs`. Implement `crates/domain/src/disputes.rs` _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_
- [x] 2.3 TEST `POST /buyer/orders/{id}/disputes` (valid, jendela, input salah, ganda, idempotensi) di `backend/tests/dispute_open.rs`. Implement `services/dispute_flow.rs`, `routes/buyer/disputes.rs` _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_
- [x] 2.4 TEST validasi bukti (magic-bytes, kepemilikan media, batas foto/video) di `backend/tests/dispute_evidence.rs`. Implement _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_
- [x] 2.5 TEST pesan sengketa batas 10 dan bukti tambahan di `backend/tests/dispute_messages.rs`. Implement _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_
- [x] 2.6 TEST tanggapan penjual ACCEPT/CONTEST di `backend/tests/dispute_seller_respond.rs`. Implement `routes/seller/disputes.rs` _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_
- [x] 2.7 TEST job `DISPUTE_SELLER_DEADLINE` (Clock) di `backend/tests/job_dispute_deadline.rs`. Implement `worker/handlers/dispute_deadline.rs` _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_
- [x] 2.8 TEST keputusan mediator (tiga keputusan, catatan, peran, ganda, konkurensi) di `backend/tests/dispute_decision.rs`. Implement `routes/admin/disputes.rs` _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_
- [x] 2.9 TEST `request-evidence` di `backend/tests/dispute_request_evidence.rs`. Implement _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_
- [x] 2.10 TEST T21 sanggah + job `FINALIZE_DELIVERY_FAILED` + T19 di `backend/tests/delivery_failed_contest.rs`. Implement _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_
- [x] 2.11 TEST SLA alert `DISPUTE_ADMIN_SLA_ALERT` di `backend/tests/job_dispute_sla.rs`. Implement _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_
- [x] 2.12 TEST pembuatan ledger T17 (nominal, `due_at`) di `backend/tests/refund_ledger_create.rs`. Implement `crates/db/src/disputes.rs` _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_
- [x] 2.13 TEST mark-paid, confirm, `received=false` di `backend/tests/refund_flow.rs`. Implement _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_
- [x] 2.14 TEST `REFUND_SETTLEMENT_CHECK`, mark-defaulted (suspend toko, strike), force di `backend/tests/refund_default.rs`. Implement `worker/handlers/refund_check.rs` _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_
- [x] 2.15 TEST permintaan strike ke `StrikePort` (kode tepat) di `backend/tests/dispute_strike_requests.rs`. Implement _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_
- [x] 2.16 TEST matriks IDOR/RBAC semua endpoint sengketa dan refund di `backend/tests/idor_matrix.rs` (bagian sengketa). Implement guard _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_

## 3. Web (Svelte)
- [x] 3.1 TEST halaman `/seller/disputes` dan `[id]` (vitest) di `web/src/routes/(seller)/seller/(app)/disputes/page.test.ts`. Implement _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_
- [x] 3.2 TEST halaman `/admin/disputes` dan `[id]` (antrean, keputusan, guard peran) di `web/src/routes/(admin)/admin/(app)/disputes/page.test.ts`. Implement _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_

## 4. After code
- [x] 4.1 Regenerasi `openapi/openapi.json`, klien TS/Dart; daftarkan handler job ke runner `notifications-worker` _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_
- [x] 4.2 Dokumentasi izin dan kode strike yang diminta _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_

## 5. Test data
- [x] 5.1 Fixture `e2e/fixtures/disputes.ts` (order, media, sengketa, ledger, Clock hook) _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_
- [x] 5.2 Subflow Maestro `.maestro/subflows/seed-dispute.yaml` dan berkas gambar uji `.maestro/assets/` _(selesai 2026-12-06: subflow+aset; Semantics id; widget test buyer 7 dan seller 6 hijau)_

## 6. E2E (Playwright)
- [x] 6.1 `e2e/tests/disputes-refunds/*.spec.ts`: C01, C04, C05, N01–N05, E01–E06, M01–M06 _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_
- [x] 6.2 Run twice: `npx playwright test e2e/tests/disputes-refunds` green _(selesai 2026-12-06: kode+tes hijau; lihat design.md Keputusan saat apply)_

## 6m. Mobile (Maestro)
- [x] 6m.1 Tambah `Semantics(identifier:)` di `mobile-buyer/lib/features/disputes/` dan `mobile-seller/lib/features/disputes/` sesuai Screens _(selesai 2026-12-06: subflow+aset; Semantics id; widget test buyer 7 dan seller 6 hijau)_
- [x] 6m.2 TEST widget `mobile-buyer/test/disputes/*_test.dart` dan `mobile-seller/test/disputes/*_test.dart`: see it fail. Implement form, upload antre, status, tanggapan _(selesai 2026-12-06: subflow+aset; Semantics id; widget test buyer 7 dan seller 6 hijau)_
- [x] 6m.3 `(cd mobile-buyer && flutter build apk --debug --flavor dev)` dan seller sukses `TODO(verify)` _(selesai 2026-12-06: kedua APK debug dev sukses dibangun)_
- [x] 6m.4 `.maestro/flows/disputes-refunds/` flow C02, C03, N06, E07, satu file per id, `clearState: true` _(selesai 2026-12-06: C02,N06,E07,C03 hijau 2x di emulator API 35 (scripts/e2e-disputes.sh); unggah foto via galeri sistem tidak diotomasi, diuji widget test)_
- [x] 6m.5 Run twice di emulator: `maestro test --include-tags=disputes-refunds .maestro/` green _(selesai 2026-12-06: C02,N06,E07,C03 hijau 2x di emulator API 35 (scripts/e2e-disputes.sh); unggah foto via galeri sistem tidak diotomasi, diuji widget test)_

## 7. Local gate
- [x] 7.1 Full backend + web suites, lint, type-check, `cargo sqlx prepare --check`, contract check, `openspec validate disputes-refunds --strict` _(selesai 2026-12-06: fmt, clippy, cargo test --workspace, sqlx prepare, OpenAPI sama, web lint/check/vitest 108, flutter analyze+test 106 x2, openspec validate)_

## 8. Deploy
- [ ] 8.1 Di tangan owner _(BLOCKED: review, merge, deploy staging lalu prod adalah aksi owner)_
- [ ] 8.2 Mobile: AAB release dengan kunci CI, unggah Play internal (aksi owner) _(BLOCKED: butuh keystore CI)_

## 9. Definition of Done
- [ ] 9.1 `openspec/definition-of-done.md` lulus dengan bukti
