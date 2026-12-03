## Why
Setelah checkout (T1) membuat pesanan `PENDING_SELLER`, pesanan harus berjalan sampai selesai dengan status yang tidak ambigu, stok yang tidak oversell, dan serah-terima COD yang melindungi pembeli dan penjual (PIN + GPS). Tanpa state machine tunggal dan protokol PIN, klaim fiktif dan race condition tidak bisa dicegah (FRD G1, G2, G7, G13).

**FRD**: G1, G2, G7, G13, §3.2, §3.4, §3.5, T2–T13, T15, SEC-23, SEC-25, BUY-ORD-01..04, SEL-ORD-01..07, ADM-ORD-01.

## What Changes
- Menambah `OrderStateMachine` (crate `domain`) + trigger DB `enforce_order_transition` untuk T2–T13, T15 dan tepi T21 (T21 dimiliki `disputes-refunds`; trigger memuat pasangan itu).
- Reservasi stok saat `ACCEPTED` dengan flag `order_items.stock_deducted`; pengembalian stok pada T4/T7/T8/T9.
- Protokol PIN serah-terima: terbit saat T10, hanya ke pembeli, lockout 5 percobaan/30 menit, kedaluwarsa, reissue, alternatif QR.
- Alur pengantaran gagal (T12) dengan bukti (`order_delivery_failures`).
- Pembukaan nomor/alamat pembeli setelah `ACCEPTED`; chat order terbatas (`order_messages`).
- Layar APK Pembeli (daftar/detail, batal, PIN `FLAG_SECURE`, konfirmasi diterima), APK Penjual (inbox + alarm, terima/tolak, antar, serah-terima, gagal, batal), halaman Web Seller paritas, dan Web Admin monitoring + batalkan paksa.
- Event real-time: SSE `ch:orders:{store_id}` / `ch:orders:admin` + polling `updated_since`.

## Non-goals
- T1 (pembuatan pesanan) → `cart-checkout-cod`. T14, T16–T21, sengketa, refund → `disputes-refunds`.
- Runner job dan pengiriman WA/FCM → `notifications-worker` (change ini hanya mendefinisikan transisi T5/T9 yang dipanggil runner).
- Perhitungan strike/penalti → `fraud-reputation` (change ini hanya meminta kode strike).
- Dashboard penjual (`/seller/dashboard`) → `seller-landing-dashboard`.
- iOS dan kurir pihak ketiga: di luar cakupan v1 (FRD §7.8).

## Impact
- Pages per role: SELLER: `/seller/orders`, `/seller/orders/[id]`; ADMIN: `/admin/orders`, `/admin/orders/[id]`.
- APIs / events / data: `/buyer/orders*`, `/buyer/orders/{id}/handover|cancel|confirm-received|messages`, `/seller/orders*` (accept, reject, preparing, dispatch, deliver, delivery-failed, cancel, handover/reissue, messages), `/admin/orders*` (+`/stream`, `/force-cancel`); tabel `orders`, `order_items`, `order_status_history`, `order_handovers`, `order_delivery_failures`, `order_messages`; event `order.status_changed` → outbox + Redis `ch:orders:*`.
- Modules called: `gps-integrity` (integrity + GPS), `notifications-worker` (outbox), `fraud-reputation` (strike), `media-upload-pipeline` (foto bukti), `platform-foundation` (settings, Clock).
- Builds on: `auth-rbac-isolation`, `cart-checkout-cod` (T1), `store-onboarding-kyc`.
- Platforms: web (Playwright), api (Playwright `request`), android (Maestro). Screens: BUYER: orders list/detail/cancel/PIN; SELLER: inbox, order detail, deliver, failed.
- E2E scenarios: 5 C, 7 N, 8 E, 5 M (Playwright web/API; Maestro android: C02, C03, N06, N07, E06, E07, E08).

## Risks
- Race accept ganda / stok terakhir: `SELECT … FOR UPDATE` + `version` + uji konkurensi.
- PIN bocor lewat log/WA: tes yang memeriksa respons seller, outbox dan log tidak memuat PIN.
- Timer auto-cancel sulit diuji: `Clock` trait + hook uji `E2E_TEST_HOOKS=1` (hanya non-prod) `[DERIVED]`.
