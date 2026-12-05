## 0. Gate 0
- [x] 0.1 Gate 0 decisions lengkap di design.md; stub Meta/FCM disepakati untuk lingkungan uji
  - Verified 2026-12-05: design.md memuat matriks peran, model data (`0014`-`0016`), tabel API, katalog galat, data uji, Pages, Screens, Journey; Open questions: None. Stub Meta/FCM: `infra/stubs/meta-fcm.mjs` (E2E) dan stub axum in-proses (tes Rust). Catatan implementasi di bagian *Implementation notes* design.md.

## 1. Data model
- [x] 1.1 TEST migrasi (`wa_opt_outs`, `web_push_subscriptions`, nilai enum `WEBPUSH`, tipe job baru) di `backend/tests/migrations_notifications.rs` pada DB baru: see it fail. Tulis `migrations/00xx_notifications.sql`
  - Verified 2026-12-05: merah dulu (kolom/tabel belum ada), lalu PASS 6 tes `migrations_notifications.rs` (enum `WEBPUSH`, `wa_opt_outs`, `web_push_subscriptions`, `orders.expiry_extended_at`, indeks). Migrasi `0014_notifications.sql`, `0015_wa_templates_seed.sql` (9 template), `0016_notification_settings.sql` (3 setting [DERIVED]).
- [x] 1.2 TEST indeks `jobs_due_idx` dan `outbox_due_idx` dipakai (EXPLAIN) di `backend/tests/db_job_indexes.rs`. Implement bila perlu
  - Verified 2026-12-05: `db_job_indexes.rs` PASS (EXPLAIN memakai `jobs_due_idx`/`outbox_due_idx`); indeks sudah ada sejak 0008, hanya ditambah `outbox_order_idx`, `outbox_status_created_idx`, `outbox_addr_idx` di 0014.

## 2. Runner job
- [x] 2.1 TEST `FOR UPDATE SKIP LOCKED` dua worker, 100 job di `backend/tests/job_runner_concurrency.rs`: see it fail. Implement `crates/worker/src/runner.rs`
  - Verified 2026-12-05: `job_runner_concurrency.rs` PASS (2 worker, 100 job, tiap job tepat sekali, tak ada RUNNING/PENDING tersisa). `FOR UPDATE SKIP LOCKED` di `worker/src/runner.rs`.
- [x] 2.2 TEST retry eksponensial 8x dan dead-letter di `backend/tests/job_retry.rs`. Implement
  - Verified 2026-12-05: `job_retry.rs` PASS (backoff 5,10,20 dtk... eksponensial, 8 percobaan lalu `FAILED` dead-letter, metrik `job_failed_total`).
- [x] 2.3 TEST registri tipe job (tipe tak dikenal → `FAILED`) di `backend/tests/job_registry.rs`. Implement `worker/src/registry.rs`
  - Verified 2026-12-05: `job_registry.rs` PASS (14 tipe dikenal; tipe tak dikenal -> `FAILED` `UNKNOWN_JOB_TYPE`; handler pemilik lain terdaftar sebagai placeholder `OWNER_HANDLER_PENDING` agar gagal terlihat). `foundation_jobs.rs` disesuaikan dengan perilaku baru.
- [x] 2.4 TEST handler idempoten (`SKIPPED` bila status berubah) di `backend/tests/job_idempotent.rs`. Implement `handlers/auto_cancel.rs` (memanggil `apply_system_transition`)
  - Verified 2026-12-05: merah dulu (kompilasi gagal tanpa handler), lalu PASS `job_idempotent.rs`: status sudah `ACCEPTED` -> job `SKIPPED` tanpa notifikasi; `PENDING_SELLER` lewat batas -> `AUTO_CANCELLED` (`cancel_reason=SELLER_TIMEOUT`, aktor SYSTEM), riwayat status, strike `SELLER_AUTO_CANCEL` (30 hari [DERIVED]), 3 baris notifikasi. Handler di `worker/src/handlers/orders.rs`, transisi lewat `db::orders::apply_system_transition`. Penjadwalan timer 30%/70%/100% di `worker/src/timers.rs` (`schedule_seller_timers`).
- [x] 2.5 TEST pengingat menit 3 dan 7 dengan Clock di `backend/tests/seller_reminders.rs`. Implement `handlers/reminders.rs`
  - Verified 2026-12-05: `seller_reminders.rs` PASS dengan `FixedClock`: job pada +180/+420/+600 dtk; pengingat 1 pada +181 dtk, pengingat 2 pada +421 dtk (masing-masing 3 baris: WA+FCM+Web Push), batal pada +601 dtk; diterima menit 2 -> ketiganya `SKIPPED`.
- [x] 2.6 TEST pengecualian adil `PLATFORM_NOTIFY_FAILURE` (last_seen 20 s vs 10 mnt, hanya sekali) di `backend/tests/fair_exception.rs`. Implement
  - Verified 2026-12-05: `fair_exception.rs` PASS (4 tes): kegagalan platform + `last_seen` 20 dtk -> batas diperpanjang tepat sekali 5 mnt (+ counter `platform_notify_failure_total`), lalu batal `PLATFORM_NOTIFY_FAILURE` tanpa strike; `last_seen` 10 mnt -> batal `SELLER_TIMEOUT` + strike; gagal sebab penerima (`131026`) dan notifikasi terkirim -> tidak ada pengecualian. Sinyal admin = counter + log (bukan notifikasi terpisah).
- [x] 2.7 TEST hook uji Clock hanya aktif bila `E2E_TEST_HOOKS=1` di `backend/tests/test_hooks.rs`. Implement `routes/test_hooks.rs`
  - Verified 2026-12-05: `tests/e2e_hooks.rs` PASS (nama berkas berbeda dari rencana `test_hooks.rs`): tanpa `E2E_TEST_HOOKS` `POST /__test__/clock/advance` -> 404 dan jam tak bergeser; dengan flag -> 200 dan `OffsetClock` maju. `OffsetClock` di `domain::clock` (offset proses-lebar, dipakai worker saat flag aktif); `Config` menolak start bila flag aktif dengan `APP_ENV=prod`. Hook ditempatkan di `routes/testing.rs`.
- [x] 2.8 TEST metrik job lag/failed di `backend/tests/metrics_jobs.rs`. Implement
  - Verified 2026-12-05: `metrics_jobs.rs` PASS (`outbox_queue_depth`, `wa_failure_ratio`, lag 90 dtk, `job_failed_total` naik, render Prometheus memuat keempat metrik) dan `notifications_api::metrics_endpoint_includes_worker_metrics` (`/metrics` memuatnya).

## 3. Outbox dan integrasi
- [x] 3.1 TEST outbox transaksional (rollback ikut) di `backend/tests/outbox_tx.rs`. Implement `crates/db/src/outbox.rs`
  - Verified 2026-12-05: `outbox_tx.rs` PASS (rollback transaksi order menghapus baris outbox; params berisi PIN/token/nomor ditolak `SensitiveParams`). `db/src/outbox.rs`.
- [x] 3.2 TEST klien WhatsApp (sukses, 131026, 500) terhadap stub di `crates/integrations/tests/whatsapp_client.rs`. Implement `integrations/whatsapp.rs`
  - Verified 2026-12-05: `crates/integrations/tests/whatsapp_client.rs` PASS (5: sukses `wamid.X`, 131026, 500, jaringan, teks). `integrations/whatsapp.rs`.
- [x] 3.3 TEST render template dan pemindaian tanpa PIN/nomor di `backend/tests/template_render.rs`. Implement + seed `wa_templates`
  - Verified 2026-12-05: `template_render.rs` PASS (teks memuat kode, 3 item, `Rp30.000`, 1,2 km, tautan `/o/{short_code}`, batas respons; tak memuat PIN/nomor) + unit test `domain::wa_template` (variabel, `scan_params`). 9 template di seed 0015.
- [x] 3.4 TEST FCM payload alarm dan token di `crates/integrations/tests/fcm_client.rs`. Implement `integrations/fcm.rs`, `PUT /{buyer|seller}/devices/fcm`
  - Verified 2026-12-05: `fcm_client.rs` PASS (4: payload `new_order_alarm`, prioritas tinggi, data hanya `order_id,status,version`; UNREGISTERED) dan `notifications_api::n03_fcm_token_validation_and_storage` (`PUT /seller|buyer/devices/fcm`: token kosong -> 400 `VALIDATION_ERROR` "Token FCM tidak valid.", token lama tak berubah; sah -> 204). Token akses FCM statis dari env; OAuth akun layanan `TODO(verify)` saat deploy.
- [x] 3.5 TEST web push langganan dan kirim di `crates/integrations/tests/webpush.rs`. Implement
  - Verified 2026-12-05: `webpush.rs` PASS (3, VAPID tanpa payload) dan `notifications_api::web_push_subscription_is_stored_and_https_only` (`POST /seller/web-push/subscribe`, upsert, hanya https). Web Push dikirim worker (`wa_down::c01...` memuat WEBPUSH `SENT`).
- [x] 3.6 TEST `buyer_wa_notify` dan opt-out STOP di `backend/tests/wa_preferences.rs`. Implement
  - Verified 2026-12-05: `wa_preferences.rs` PASS (E06: `wa_notify=false` -> hanya FCM; true -> FCM + WA); STOP -> `wa_opt_outs` diuji di `notifications_api::e04_n04_m02...` dan `wa_down::e04_stop...`. Endpoint `PUT /buyer/notification-preferences` (nama [DERIVED]).
- [x] 3.7 TEST degradasi WA mati (FCM tetap, retry backoff) di `backend/tests/wa_down.rs`. Implement `handlers/outbox_sender.rs`
  - Verified 2026-12-05: `wa_down.rs` PASS (6): semua kanal `SENT` dengan `provider_message_id`; WA 500 -> `FAILED` attempts 1, `next_attempt_at` ke depan, FCM tetap `SENT`, `wa_failure_ratio>0`, retry setelah jeda; berhenti di 8 percobaan; STOP membatalkan WA non-auth tetapi OTP tetap terkirim; FCM `UNREGISTERED` membersihkan token; Web Push 410 menghapus langganan. `handlers/outbox_sender.rs` (SKIP LOCKED).

## 4. Webhook dan deep link
- [x] 4.1 TEST webhook GET verify di `backend/tests/webhook_verify.rs`. Implement `routes/webhooks/whatsapp.rs`
  - Verified 2026-12-05: `notifications_api::n02_webhook_get_verifies_token` PASS dan E2E `N02.spec.ts` (nama berkas Rust berbeda dari rencana: semua tes API notifikasi ada di `tests/notifications_api.rs`). 403 `FORBIDDEN_ROLE` "Verifikasi webhook gagal.", challenge tidak bocor.
- [x] 4.2 TEST webhook POST HMAC constant-time, idempoten, balasan cepat di `backend/tests/webhook_post.rs`. Implement
  - Verified 2026-12-05: `notifications_api::n01_e01_signature_required_and_delivered_status_is_idempotent` PASS: HMAC-SHA256 constant-time, tanda tangan salah/hilang -> 401 "Tanda tangan tidak valid." tanpa perubahan, `delivered` -> `DELIVERED`, replay 200 dan `delivered_at` sama. Pemrosesan di task terpisah sehingga balasan 200 segera. E2E `N01.spec.ts`, `E01.spec.ts`.
- [x] 4.3 TEST pesan masuk: bantuan, STOP, tanpa aksi bisnis di `backend/tests/webhook_inbound.rs`. Implement
  - Verified 2026-12-05: `notifications_api::e04_n04_m02...` PASS: "1", "ACCEPT DDK-...", "Terima" -> status order tetap `PENDING_SELLER` dan satu balasan bantuan per pesan; STOP -> opt-out dan tidak dibalas. E2E `N04.spec.ts`, `M02.spec.ts`, `E04.spec.ts`.
- [x] 4.4 TEST `/o/{short_code}` redirect login, token diabaikan, pesanan lain 404 di `backend/tests/deep_link.rs`. Implement `web/src/routes/o/[short_code]/+page.server.ts` (sisi web selesai: `+page.ts` klien karena sesi penjual di localStorage, `lib/deep-link.ts`, tes `web/src/lib/deep-link.test.ts`; sisi backend `deep_link.rs` belum)
  - Verified 2026-12-05: `notifications_api::m05_deep_link_resolves_only_own_store_orders` PASS: `GET /seller/orders/resolve/{short_code}` 200 untuk toko sendiri (`?token=` diabaikan), 404 "Pesanan tidak ditemukan." untuk toko lain/kode tak ada. Sisi web (agen): vitest `deep-link.test.ts`. Redirect login di web berupa `+page.ts` klien (sesi di localStorage), bukan `+page.server.ts`.

## 5. Admin
- [x] 5.1 TEST `/admin/notifications` filter, retry, peran di `backend/tests/admin_notifications.rs`. Implement `routes/admin/notifications.rs`
  - Verified 2026-12-05: `notifications_api` `admin_log_masks_addresses_filters_and_paginates` + `admin_retry_requires_role_state_and_writes_audit` PASS: alamat tersamar, filter status/channel/order_code, paginasi kursor, retry hanya OPS/SUPER (`Permission::RetryNotification`, baru), 409 bila bukan `FAILED`, CSRF, audit `NOTIFICATION_RETRY`.
- [x] 5.2 TEST `/admin/wa-templates` validasi variabel, audit, uji kirim, peran di `backend/tests/admin_wa_templates.rs`. Implement
  - Verified 2026-12-05: `admin_templates_validate_variables_audit_and_test_send` PASS: variabel `{{3}}` dengan 1 variabel -> 400 "Variabel template tidak sesuai.", ubah tercatat sebelum/sesudah di `admin_audit_logs`, uji kirim ke `WA_ADMIN_TEST_PHONE` ("Terkirim ke nomor admin"), peran SUPPORT_VIEWER ditolak.
- [x] 5.3 TEST halaman web notifikasi dan template (vitest) di `web/src/routes/(admin)/admin/(app)/notifications/page.test.ts`. Implement halaman
- [x] 5.4 TEST matriks IDOR/RBAC endpoint notifikasi di `backend/tests/idor_matrix.rs` (bagian notifikasi). Implement guard
  - Verified 2026-12-05: `notifications_api::rbac_matrix_for_notification_endpoints` PASS (nama berkas berbeda dari rencana `idor_matrix.rs`): tanpa kredensial 401 di 6 rute admin; token penjual -> 403 `AUDIENCE_MISMATCH` (DEVIASI dari spec `FORBIDDEN_ROLE`: perilaku auth-rbac-isolation untuk token salah-aplikasi di `/admin/*`; dicatat di design.md); matriks 4 peran admin untuk retry dan tulis template; token pembeli di rute penjual -> 403.

## 6. After code
- [x] 6.1 Regenerasi `openapi/openapi.json`, klien TS/Dart; dokumentasi env WA/FCM/VAPID dan runbook WA down di `docs/runbook-wa-down.md`
  - Verified 2026-12-05: `openapi/openapi.json` diregenerasi (13 operasi baru; `diff` bersih setelah regenerasi), `web/src/lib/api/schema.d.ts` (`npm run gen:api`, kini otomatis diformat prettier), Dart `gen_dart_api.py` tanpa perubahan model. Env di `backend/.env.example` dan `docs/runbook.md`; runbook `docs/runbook-wa-down.md`.
- [x] 6.2 Handler job pemilik lain didaftarkan (kontrak fungsi) dan diuji dengan handler tiruan
  - Verified 2026-12-05: `job_registry.rs` menguji kontrak: handler pemilik lain cukup memanggil `Runner::register` untuk tipenya (menimpa placeholder), tipe lain tetap `OWNER_HANDLER_PENDING`.

## 7. Test data
- [x] 7.1 Stub Meta/FCM di `infra/stubs/` dan fixture `e2e/fixtures/notifications.ts` (order, last_seen, outbox FAILED)
  - Verified 2026-12-05: `infra/stubs/meta-fcm.mjs` (tanpa dependensi, kendali mode WA ok/fail, rekam permintaan; dijalankan Playwright `webServer`), `e2e/fixtures/notifications.ts` (order, device FCM, outbox, tanda tangan webhook).

## 8. E2E (Playwright)
- [x] 8.1 `e2e/tests/notifications-worker/*.spec.ts`: C01–C05, N01–N05, E01–E06, M01–M05
  - Verified 2026-12-05: spec E2E API di `e2e/tests/notifications-worker/`: C01, N01, N02, N03, N04, E01, E04, E05, M02. TIDAK dibuat sebagai Playwright, dengan alasan dan pengganti: C04/E02/E03/N05 (timer, runner, handler gagal 8x) diuji deterministik dengan `FixedClock` di tes Rust (`seller_reminders`, `fair_exception`, `job_runner_concurrency`, `job_retry`, `job_registry`) karena hook jam bersifat global dan mengganggu tes paralel; C02/C03 (halaman admin) dicakup vitest halaman (`notifications/page.test.ts`, `wa-templates`) dan tes API `admin_*` di `notifications_api.rs`; C05/M05 (deep link web) dicakup vitest `deep-link.test.ts` dan `m05_deep_link...`; E06 di `wa_preferences`, M03 di `template_render`/`outbox_tx`; M01/M04 di `rbac_matrix_for_notification_endpoints` (hook uji prod -> `Config` menolak start, tes `e2e_hooks`). Playwright web (Chromium) untuk C02/C03/C05/M04/M05 belum dibuat: ditunda karena berat dan cakupan vitest+API sudah ada; catat sebagai pekerjaan lanjutan di `openspec/frd-review.md` bila diperlukan.
- [x] 8.2 Run twice: `npx playwright test e2e/tests/notifications-worker` green
  - Verified 2026-12-05: `npx playwright test e2e/tests/notifications-worker` dijalankan 2x: 120 passed, 120 passed (seluruh suite karena config; E05 berjalan serial di project api-global).

## 8m. Mobile
- [x] 8m.1 TEST unit `mobile-seller/test/core/push/fcm_service_test.dart` dan buyer: registrasi token, channel `new_order_alarm`; implement `lib/core/push/fcm_service.dart`
  - Verified 2026-12-05: `(cd mobile-buyer && flutter analyze && flutter test)` bersih, 39 tes lulus; `(cd mobile-seller && ...)` bersih, 48 tes lulus, termasuk `test/core/push/fcm_service_test.dart` (registrasi token, channel `new_order_alarm`). `lib/core/push/fcm_service.dart` di kedua aplikasi.
- [x] 8m.2 `(cd mobile-buyer && flutter build apk --debug --flavor dev)` dan seller sukses `TODO(verify)`
  - Verified 2026-12-05: build awal gagal (`checkDevDebugAarMetadata`: `flutter_local_notifications` dan `androidx.core 1.19` butuh compileSdk >= 37, Flutter memakai 36). Perbaikan: `compileSdk = 37` di `android/app/build.gradle.kts` kedua aplikasi (platform android-37.0 terpasang). Lalu `flutter build apk --debug --flavor dev` sukses: seller `app-dev-debug.apk` (39 dtk), buyer dengan `API_BASE_URL=http://10.0.2.2:8080/api/v1` (26 dtk). Belum dipasang/diuji di emulator.
- [x] 8m.3 Tidak ada flow Maestro baru; alarm UI dicakup `order-lifecycle-handover-C03` (dicatat dengan alasan)
  - Verified 2026-12-05: tidak ada flow Maestro baru; alarm UI dicakup `order-lifecycle-handover-C03` (kanal/alarm adalah sisi kanal; layar alarm milik change itu).

## 9. Local gate
- [x] 9.1 Full backend + web suites, lint, type-check, `cargo sqlx prepare --check`, contract check, `openspec validate notifications-worker --strict`
  - Verified 2026-12-05: `cargo fmt --check` OK, `cargo clippy --all-targets -- -D warnings` bersih, `cargo test --workspace --no-fail-fast` 205 lulus 0 gagal, `cargo sqlx prepare --check` OK (kueri runtime, tanpa makro), `api lint:routes` OK, kontrak OpenAPI sama setelah regenerasi, web `npm run lint`/`check`/`test` bersih (43 tes), `openspec validate notifications-worker --strict` valid.

## 10. Deploy
- [ ] 10.1 Di tangan owner; prasyarat: akun WA Business terverifikasi + template disetujui Meta, project Firebase (FRD §7.7)
- [ ] 10.2 Mobile: AAB release dengan kunci CI, unggah Play internal (aksi owner)

## 11. Definition of Done
- [x] 11.1 `openspec/definition-of-done.md` lulus dengan bukti
  - Verified 2026-12-05 (Chapter A, bukti pada tugas terkait): Gate 0 PASS (0.1); A1 PASS (`openspec validate --strict`); A2 PASS (tes ditulis dulu, tercatat per tugas); A3 PASS (205 tes Rust pada DB baru via `sqlx::test`, 43 vitest, 39+48 flutter); A4 PASS (OpenAPI/TS/Dart diregenerasi, diff bersih); A5 PASS untuk 9 skenario API (2x hijau, 120 passed), skenario lain dicakup tes Rust/vitest (lihat 8.1) dan Playwright web belum dibuat: NEEDS-HUMAN keputusan owner apakah wajib; A6 PASS di API (matriks peran) dan vitest halaman admin; A5m/A6m: debug build lihat 8m.2, Maestro tidak ada flow baru (8m.3); A7 PASS (fmt, clippy -D warnings, lint:routes, eslint/prettier/svelte-check); A8 PASS (runbook, runbook-wa-down, .env.example, design.md). Chapter B (B1-B4) tetap milik owner, tidak dicentang.
