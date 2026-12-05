## 0. Gate 0
- [ ] 0.1 Gate 0 decisions lengkap di design.md; stub Meta/FCM disepakati untuk lingkungan uji

## 1. Data model
- [ ] 1.1 TEST migrasi (`wa_opt_outs`, `web_push_subscriptions`, nilai enum `WEBPUSH`, tipe job baru) di `backend/tests/migrations_notifications.rs` pada DB baru: see it fail. Tulis `migrations/00xx_notifications.sql`
- [ ] 1.2 TEST indeks `jobs_due_idx` dan `outbox_due_idx` dipakai (EXPLAIN) di `backend/tests/db_job_indexes.rs`. Implement bila perlu

## 2. Runner job
- [ ] 2.1 TEST `FOR UPDATE SKIP LOCKED` dua worker, 100 job di `backend/tests/job_runner_concurrency.rs`: see it fail. Implement `crates/worker/src/runner.rs`
- [ ] 2.2 TEST retry eksponensial 8x dan dead-letter di `backend/tests/job_retry.rs`. Implement
- [ ] 2.3 TEST registri tipe job (tipe tak dikenal → `FAILED`) di `backend/tests/job_registry.rs`. Implement `worker/src/registry.rs`
- [ ] 2.4 TEST handler idempoten (`SKIPPED` bila status berubah) di `backend/tests/job_idempotent.rs`. Implement `handlers/auto_cancel.rs` (memanggil `apply_system_transition`)
- [ ] 2.5 TEST pengingat menit 3 dan 7 dengan Clock di `backend/tests/seller_reminders.rs`. Implement `handlers/reminders.rs`
- [ ] 2.6 TEST pengecualian adil `PLATFORM_NOTIFY_FAILURE` (last_seen 20 s vs 10 mnt, hanya sekali) di `backend/tests/fair_exception.rs`. Implement
- [ ] 2.7 TEST hook uji Clock hanya aktif bila `E2E_TEST_HOOKS=1` di `backend/tests/test_hooks.rs`. Implement `routes/test_hooks.rs`
- [ ] 2.8 TEST metrik job lag/failed di `backend/tests/metrics_jobs.rs`. Implement

## 3. Outbox dan integrasi
- [ ] 3.1 TEST outbox transaksional (rollback ikut) di `backend/tests/outbox_tx.rs`. Implement `crates/db/src/outbox.rs`
- [ ] 3.2 TEST klien WhatsApp (sukses, 131026, 500) terhadap stub di `crates/integrations/tests/whatsapp_client.rs`. Implement `integrations/whatsapp.rs`
- [ ] 3.3 TEST render template dan pemindaian tanpa PIN/nomor di `backend/tests/template_render.rs`. Implement + seed `wa_templates`
- [ ] 3.4 TEST FCM payload alarm dan token di `crates/integrations/tests/fcm_client.rs`. Implement `integrations/fcm.rs`, `PUT /{buyer|seller}/devices/fcm`
- [ ] 3.5 TEST web push langganan dan kirim di `crates/integrations/tests/webpush.rs`. Implement
- [ ] 3.6 TEST `buyer_wa_notify` dan opt-out STOP di `backend/tests/wa_preferences.rs`. Implement
- [ ] 3.7 TEST degradasi WA mati (FCM tetap, retry backoff) di `backend/tests/wa_down.rs`. Implement `handlers/outbox_sender.rs`

## 4. Webhook dan deep link
- [ ] 4.1 TEST webhook GET verify di `backend/tests/webhook_verify.rs`. Implement `routes/webhooks/whatsapp.rs`
- [ ] 4.2 TEST webhook POST HMAC constant-time, idempoten, balasan cepat di `backend/tests/webhook_post.rs`. Implement
- [ ] 4.3 TEST pesan masuk: bantuan, STOP, tanpa aksi bisnis di `backend/tests/webhook_inbound.rs`. Implement
- [ ] 4.4 TEST `/o/{short_code}` redirect login, token diabaikan, pesanan lain 404 di `backend/tests/deep_link.rs`. Implement `web/src/routes/o/[short_code]/+page.server.ts` (sisi web selesai: `+page.ts` klien karena sesi penjual di localStorage, `lib/deep-link.ts`, tes `web/src/lib/deep-link.test.ts`; sisi backend `deep_link.rs` belum)

## 5. Admin
- [ ] 5.1 TEST `/admin/notifications` filter, retry, peran di `backend/tests/admin_notifications.rs`. Implement `routes/admin/notifications.rs`
- [ ] 5.2 TEST `/admin/wa-templates` validasi variabel, audit, uji kirim, peran di `backend/tests/admin_wa_templates.rs`. Implement
- [x] 5.3 TEST halaman web notifikasi dan template (vitest) di `web/src/routes/(admin)/admin/(app)/notifications/page.test.ts`. Implement halaman
- [ ] 5.4 TEST matriks IDOR/RBAC endpoint notifikasi di `backend/tests/idor_matrix.rs` (bagian notifikasi). Implement guard

## 6. After code
- [ ] 6.1 Regenerasi `openapi/openapi.json`, klien TS/Dart; dokumentasi env WA/FCM/VAPID dan runbook WA down di `docs/runbook-wa-down.md`
- [ ] 6.2 Handler job pemilik lain didaftarkan (kontrak fungsi) dan diuji dengan handler tiruan

## 7. Test data
- [ ] 7.1 Stub Meta/FCM di `infra/stubs/` dan fixture `e2e/fixtures/notifications.ts` (order, last_seen, outbox FAILED)

## 8. E2E (Playwright)
- [ ] 8.1 `e2e/tests/notifications-worker/*.spec.ts`: C01–C05, N01–N05, E01–E06, M01–M05
- [ ] 8.2 Run twice: `npx playwright test e2e/tests/notifications-worker` green

## 8m. Mobile
- [ ] 8m.1 TEST unit `mobile-seller/test/core/push/fcm_service_test.dart` dan buyer: registrasi token, channel `new_order_alarm`; implement `lib/core/push/fcm_service.dart`
- [ ] 8m.2 `(cd mobile-buyer && flutter build apk --debug --flavor dev)` dan seller sukses `TODO(verify)`
- [ ] 8m.3 Tidak ada flow Maestro baru; alarm UI dicakup `order-lifecycle-handover-C03` (dicatat dengan alasan)

## 9. Local gate
- [ ] 9.1 Full backend + web suites, lint, type-check, `cargo sqlx prepare --check`, contract check, `openspec validate notifications-worker --strict`

## 10. Deploy
- [ ] 10.1 Di tangan owner; prasyarat: akun WA Business terverifikasi + template disetujui Meta, project Firebase (FRD §7.7)
- [ ] 10.2 Mobile: AAB release dengan kunci CI, unggah Play internal (aksi owner)

## 11. Definition of Done
- [ ] 11.1 `openspec/definition-of-done.md` lulus dengan bukti
