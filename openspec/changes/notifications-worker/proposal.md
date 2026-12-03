## Why
Penjual harus tahu ada pesanan walau WhatsApp gagal, dan timer auto-cancel tidak boleh merugikan penjual karena kegagalan platform. Dibutuhkan runner job yang andal, outbox WA/FCM/Web Push, webhook WhatsApp yang aman, dan alat admin untuk memantau pengiriman (FRD G8, G10, SYS-01, SYS-02).

**FRD**: SYS-01, SYS-02, G8, G10, §6.8, ADM-WA-01, ADM-CFG-02, §7.7 (WA down), §7.9 butir 6 (Clock).

## What Changes
- Runner job `FOR UPDATE SKIP LOCKED` (5 detik, 50 job), handler idempoten, registri tipe job, retry eksponensial 8x, dead-letter, pengecualian adil `PLATFORM_NOTIFY_FAILURE`, pengingat menit 3 dan 7.
- Outbox transaksional dan pengirim WhatsApp Cloud API (template), FCM paralel, Web Push, kontrak channel alarm `new_order_alarm`.
- Webhook `GET/POST /webhooks/whatsapp` (HMAC, idempoten, STOP, balasan bantuan, tanpa aksi bisnis).
- Deep link `/o/{short_code}` wajib login; preferensi `buyer_wa_notify`; degradasi saat WA mati.
- Web Admin: `/admin/notifications` (log + retry + kesehatan) dan `/admin/wa-templates`.
- Flutter: `fcm_service.dart` dan channel alarm di kedua APK (kerangka push; layar alarm dimiliki `order-lifecycle-handover`).
- Hook uji `E2E_TEST_HOOKS=1` `[DERIVED]` untuk memajukan `Clock`.

## Non-goals
- Pembuatan job timer T1 → `cart-checkout-cod`. Logika transisi T5/T9/T15 → `order-lifecycle-handover`; logika job sengketa/refund → `disputes-refunds`; `RELEASE_COD_BAN`/`STRIKE_DECAY` → `fraud-reputation`; `PURGE_*` housekeeping SYS-05 → `hardening-release`. Change ini hanya menjalankannya.
- Aksi bisnis lewat balasan WhatsApp (ditolak demi keamanan, FRD SYS-02).
- Provider SMS: hanya antarmuka `SmsProvider`, nonaktif (frd-review A7).
- Verifikasi allowlist IP Meta (opsional, SEC-38 milik `hardening-release`).

## Impact
- Pages per role: OPS_ADMIN/SUPER_ADMIN: `/admin/notifications`, `/admin/wa-templates`; SUPPORT_VIEWER/DISPUTE_MEDIATOR: `/admin/notifications` (baca); semua peran penjual: deep link `/o/[short_code]`.
- APIs / events / data: `/webhooks/whatsapp` (GET, POST), `/admin/notifications`, `/admin/notifications/{id}/retry`, `/admin/wa-templates`, `PUT /buyer/devices/fcm`, `PUT /seller/devices/fcm`, `POST /seller/web-push/subscribe`, `GET /o/{short_code}`; tabel `jobs`, `notification_outbox`, `wa_templates`, `devices`; metrik Prometheus job lag, rasio gagal WA.
- Modules called: `order-lifecycle-handover` (transisi sistem), `disputes-refunds`, `fraud-reputation`, `platform-foundation` (settings, Redis), `auth-rbac-isolation` (peran admin).
- Builds on: `platform-foundation`, `auth-rbac-isolation`.
- Platforms: web (Playwright), api (Playwright `request`), android (kerangka FCM; alarm UI dites di `order-lifecycle-handover-C03` via Maestro).
- E2E scenarios: 5 C, 5 N, 6 E, 5 M (Playwright web/API; tanpa flow Maestro baru).

## Risks
- Provider WA tidak tersedia di uji: stub server Meta/FCM di `infra/` (`TODO(verify)`).
- Template Meta ditolak: status `meta_status` terlihat di admin; WA bukan satu-satunya kanal.
- Kebocoran data di pesan: uji pemindaian `params` outbox untuk PIN/nomor pembeli.
