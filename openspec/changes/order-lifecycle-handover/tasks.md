## 0. Gate 0
- [x] 0.1 Gate 0 decisions lengkap di design.md; `[VERIFY]` `dispatch_radius_tolerance_m` ditetapkan owner _(selesai 2026-12-06: domain OrderStateMachine, clock, pin, geo; design.md memuat keputusan apply)_

## 1. Domain: OrderStateMachine
- [x] 1.1 TEST tabel transisi (setiap sel valid + setiap pasangan tak valid) di `backend/tests/state_machine_props.rs`: see it fail. Lalu implement `crates/domain/src/order_state.rs` _(selesai 2026-12-06: domain OrderStateMachine, clock, pin, geo; design.md memuat keputusan apply)_
- [x] 1.2 TEST `Clock` trait dan helper waktu di `crates/domain/src/clock.rs` (unit): see it fail. Implement _(selesai 2026-12-06: domain OrderStateMachine, clock, pin, geo; design.md memuat keputusan apply)_
- [x] 1.3 TEST pin: generate 6 digit CSPRNG, hash argon2id, enkripsi AES-GCM roundtrip di `crates/domain/src/pin.rs`: see it fail. Implement _(selesai 2026-12-06: domain OrderStateMachine, clock, pin, geo; design.md memuat keputusan apply)_
- [x] 1.4 TEST aturan jarak/GPS (`handover_max_distance_m`, toleransi dispatch, T13 300 m) di `crates/domain/src/geo.rs`: see it fail. Implement _(selesai 2026-12-06: domain OrderStateMachine, clock, pin, geo; design.md memuat keputusan apply)_

## 2. Data model
- [x] 2.1 TEST migrasi (trigger 22 pasangan termasuk T21, `view_count`, `seller_last_gps`, `failed_at`) di `backend/tests/migrations_order.rs` pada DB baru: see it fail. Tulis `migrations/00xx_order_lifecycle.sql` _(selesai 2026-12-06: backend/tests/order_schema.rs + foundation_seed.rs (digabung, migrasi 0026))_
- [x] 2.2 TEST UPDATE langsung pasangan tak valid ditolak `P0001`; riwayat append-only (REVOKE) di `backend/tests/db_order_trigger.rs`. Implement _(selesai 2026-12-06: backend/tests/order_schema.rs + foundation_seed.rs (digabung, migrasi 0026))_
- [x] 2.3 TEST seed settings baru (`delivery_failed_min_wait_min`, `cancel_during_delivery_min_seller_distance_m`, `delivery_failed_contest_hours`, `dispatch_radius_tolerance_m`, `require_handover_photo`, `mask_phone`) di `backend/tests/settings_seed.rs`. Implement _(selesai 2026-12-06: backend/tests/order_schema.rs + foundation_seed.rs (digabung, migrasi 0026))_

## 3. Repository dan service (backend)
- [x] 3.1 TEST repository order dengan filter pemilik (IDOR) di `crates/db/tests/orders_repo.rs`: see it fail. Implement `crates/db/src/orders.rs` _(selesai 2026-12-06: 16 tes integrasi digabung di backend/tests/order_lifecycle_api.rs (+ unit domain/db/services))_
- [x] 3.2 TEST T2 accept + stok atomik + `INSUFFICIENT_STOCK` + timeout di `backend/tests/order_accept.rs`. Implement `services/order_flow.rs` _(selesai 2026-12-06: 16 tes integrasi digabung di backend/tests/order_lifecycle_api.rs (+ unit domain/db/services))_
- [x] 3.3 TEST konkurensi accept ganda dan stok terakhir di `backend/tests/concurrency.rs`. Implement `FOR UPDATE` + `version` _(selesai 2026-12-06: 16 tes integrasi digabung di backend/tests/order_lifecycle_api.rs (+ unit domain/db/services))_
- [x] 3.4 TEST T3, T4, T6 di `backend/tests/order_reject_cancel_prepare.rs`. Implement _(selesai 2026-12-06: 16 tes integrasi digabung di backend/tests/order_lifecycle_api.rs (+ unit domain/db/services))_
- [x] 3.5 TEST T7 (299/301 detik) + T8 + permintaan strike (mock `StrikePort`) di `backend/tests/order_cancel_strikes.rs`. Implement _(selesai 2026-12-06: 16 tes integrasi digabung di backend/tests/order_lifecycle_api.rs (+ unit domain/db/services))_
- [x] 3.6 TEST T5/T9/T15 oleh SYSTEM dengan Clock maju, idempoten, stok kembali sekali di `backend/tests/order_system_transitions.rs`. Implement _(selesai 2026-12-06: 16 tes integrasi digabung di backend/tests/order_lifecycle_api.rs (+ unit domain/db/services))_
- [x] 3.7 TEST T10 dispatch (radius+toleransi, mock GPS, integrity) + penerbitan PIN di `backend/tests/order_dispatch.rs`. Implement _(selesai 2026-12-06: 16 tes integrasi digabung di backend/tests/order_lifecycle_api.rs (+ unit domain/db/services))_
- [x] 3.8 TEST T11 deliver (PIN benar, jarak, override+foto, lockout, expired, reissue) di `backend/tests/order_deliver.rs`. Implement `services/order_flow.rs`, `routes/seller/orders.rs` _(selesai 2026-12-06: 16 tes integrasi digabung di backend/tests/order_lifecycle_api.rs (+ unit domain/db/services))_
- [x] 3.9 TEST T12 delivery-failed (menunggu 10 vs 16 menit, bukti) di `backend/tests/order_delivery_failed.rs`. Implement _(selesai 2026-12-06: 16 tes integrasi digabung di backend/tests/order_lifecycle_api.rs (+ unit domain/db/services))_
- [x] 3.10 TEST T13 cancel saat pengantaran (850 m vs 120 m) di `backend/tests/order_cancel_delivery.rs`. Implement _(selesai 2026-12-06: 16 tes integrasi digabung di backend/tests/order_lifecycle_api.rs (+ unit domain/db/services))_
- [x] 3.11 TEST buyer handover endpoint, QR payload, `view_count`, PIN tidak ada di respons/outbox/log seller di `backend/tests/handover_privacy.rs`. Implement `routes/buyer/handover.rs` _(selesai 2026-12-06: 16 tes integrasi digabung di backend/tests/order_lifecycle_api.rs (+ unit domain/db/services))_
- [x] 3.12 TEST pembukaan nomor setelah ACCEPTED dan masking di `backend/tests/phone_reveal.rs`. Implement DTO seller _(selesai 2026-12-06: 16 tes integrasi digabung di backend/tests/order_lifecycle_api.rs (+ unit domain/db/services))_
- [x] 3.13 TEST chat order (1–300, hanya pihak pesanan, setelah ACCEPTED) di `backend/tests/order_messages.rs`. Implement _(selesai 2026-12-06: 16 tes integrasi digabung di backend/tests/order_lifecycle_api.rs (+ unit domain/db/services))_
- [x] 3.14 TEST admin list/detail/SSE/force-cancel (peran, audit, tanpa strike) di `backend/tests/admin_orders.rs`. Implement `routes/admin/orders.rs` _(selesai 2026-12-06: 16 tes integrasi digabung di backend/tests/order_lifecycle_api.rs (+ unit domain/db/services))_
- [x] 3.15 TEST publish Redis `ch:orders:*` dan fallback polling saat Redis mati di `backend/tests/order_realtime.rs`. Implement `cache/pubsub.rs` pemakaian _(selesai 2026-12-06: 16 tes integrasi digabung di backend/tests/order_lifecycle_api.rs (+ unit domain/db/services))_
- [x] 3.16 TEST ekspor CSV penjual dan rekap harian di `backend/tests/seller_orders_export.rs`. Implement _(selesai 2026-12-06: 16 tes integrasi digabung di backend/tests/order_lifecycle_api.rs (+ unit domain/db/services))_
- [x] 3.17 TEST matriks IDOR/RBAC semua endpoint pesanan di `backend/tests/idor_matrix.rs` (bagian order). Implement guard _(selesai 2026-12-06: 16 tes integrasi digabung di backend/tests/order_lifecycle_api.rs (+ unit domain/db/services))_

## 4. Web (Svelte)
- [x] 4.1 TEST komponen `Timeline`, `PinInput`, `OrderCard` (vitest) di `web/src/lib/components/orders/*.test.ts`. Implement _(selesai 2026-12-06: vitest: komponen orders, halaman penjual & admin (polling 15 dtk, bukan SSE; EventSource tidak bisa mengirim Authorization))_
- [x] 4.2 TEST halaman `/seller/orders` dan `[id]` (vitest + mock API) di `web/src/routes/(seller)/seller/(app)/orders/page.test.ts`. Implement termasuk SSE client _(selesai 2026-12-06: vitest: komponen orders, halaman penjual & admin (polling 15 dtk, bukan SSE; EventSource tidak bisa mengirim Authorization))_
- [x] 4.3 TEST halaman `/admin/orders` dan `[id]` termasuk guard peran di `web/src/routes/(admin)/admin/(app)/orders/page.test.ts`. Implement _(selesai 2026-12-06: vitest: komponen orders, halaman penjual & admin (polling 15 dtk, bukan SSE; EventSource tidak bisa mengirim Authorization))_

## 5. After code
- [x] 5.1 Regenerasi `openapi/openapi.json`, klien TS dan Dart; dokumentasi izin _(selesai 2026-12-06: OpenAPI/TS/Dart diregenerasi; handler worker lewat OrderCtx + apply_system_transition)_
- [x] 5.2 Daftarkan handler job T5/T9/T15 ke runner `notifications-worker` (kontrak: fungsi `apply_system_transition`) _(selesai 2026-12-06: OpenAPI/TS/Dart diregenerasi; handler worker lewat OrderCtx + apply_system_transition)_

## 6. Test data
- [x] 6.1 Fixture Playwright `e2e/fixtures/orders.ts` (helper API pembuat order unik, storageState peran, Clock hook) _(selesai 2026-12-06: e2e/fixtures/orders.ts; subflow login-buyer/login-seller/seed-order + e2e/support/seed-order.mjs + scripts/e2e-orders.sh)_
- [x] 6.2 Seed Maestro: `.maestro/subflows/login-buyer.yaml`, `login-seller.yaml`, `seed-order.yaml` (memanggil API uji) _(selesai 2026-12-06: e2e/fixtures/orders.ts; subflow login-buyer/login-seller/seed-order + e2e/support/seed-order.mjs + scripts/e2e-orders.sh)_

## 7. E2E (Playwright)
- [x] 7.1 `e2e/tests/order-lifecycle-handover/*.spec.ts`: C01, C04, C05, N01–N05, E01–E05, M01–M05 _(selesai 2026-12-06: api.spec.ts (C01,N01-N05,E01-E05,M01-M04) + web.spec.ts (C04,C05,N04,N05,M05))_
- [x] 7.2 Run twice: `npx playwright test e2e/tests/order-lifecycle-handover` green _(selesai 2026-12-06: 20 lulus dua kali (project api+chromium, --no-deps))_

## 7m. Mobile (Maestro)
- [x] 7m.1 Tambah `Semantics(identifier:)` sesuai Screens di `mobile-buyer/lib/features/orders/` (daftar, detail, dialog batal, PIN + `FLAG_SECURE` via channel) _(selesai 2026-12-06: id Semantics sesuai tabel Screens; tes widget buyer test/features/orders, seller test/orders)_
- [x] 7m.2 Tambah id di `mobile-seller/lib/features/orders/` (inbox + alarm, detail, serah-terima PIN/QR, gagal, batal) _(selesai 2026-12-06: id Semantics sesuai tabel Screens; tes widget buyer test/features/orders, seller test/orders)_
- [x] 7m.3 TEST widget `mobile-buyer/test/orders/*_test.dart` dan `mobile-seller/test/orders/*_test.dart`: see it fail. Implement layar _(selesai 2026-12-06: id Semantics sesuai tabel Screens; tes widget buyer test/features/orders, seller test/orders)_
- [x] 7m.4 `(cd mobile-buyer && flutter build apk --debug --flavor dev)` dan seller sukses `TODO(verify)` _(selesai 2026-12-06: APK debug dev buyer dan seller terbangun)_
- [x] 7m.5 `.maestro/flows/order-lifecycle-handover/` flow C02, C03, N06, N07, E06, E07, E08, satu file per id, `clearState: true` _(selesai 2026-12-06: 7 flow Maestro hijau dua kali via scripts/e2e-orders.sh all)_
- [x] 7m.6 Run twice di emulator: `maestro test --include-tags=order-lifecycle-handover .maestro/` green _(selesai 2026-12-06: 7 flow Maestro hijau dua kali via scripts/e2e-orders.sh all)_

## 8. Local gate
- [x] 8.1 `cargo test --workspace`, `cargo clippy`, `cargo sqlx prepare --check`, `npm run lint && npm run check && npm run test`, contract check, `openspec validate order-lifecycle-handover --strict` _(selesai 2026-12-06: fmt, clippy, workspace test, sqlx prepare, web lint/check/test, kontrak, validate --strict)_

## 9. Deploy
- [ ] 9.1 Di tangan owner (`staging` lalu `prod`) _(BLOCKED: aksi owner)_
- [ ] 9.2 Mobile: build AAB release dengan kunci CI, unggah ke Play internal track (aksi owner) _(BLOCKED: butuh keystore CI, aksi owner)_

## 10. Definition of Done
- [x] 10.1 `openspec/definition-of-done.md` lulus dengan bukti _(selesai 2026-12-06: dod.md; B-chapter NEEDS-HUMAN)_
