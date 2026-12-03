## Why
Pada COD non-custodial platform tidak memegang uang, sehingga perlindungan pembeli bergantung pada bukti, mediasi netral, ledger refund dan sanksi (FRD G4, SEC-26). Tanpa alur sengketa dan ledger, klaim "barang tidak sesuai/tidak diterima" tidak bisa diselesaikan secara adil.

**FRD**: T14, T16–T21, §3.7, BUY-DSP-01, BUY-DSP-02, SEL-DSP-01, ADM-DSP-01, G4, SEC-26.

## What Changes
- Transisi sengketa T14 (hanya pembeli), T16, T17, T18, T19, T20, T21 (keputusan R1 dan R2) dengan tabel `disputes`, `dispute_evidence`, `dispute_messages`, `refund_ledger`.
- Pengajuan komplain pembeli (alasan, bukti foto/video, jendela waktu, idempotensi), pantau status dan pesan (maks 10), konfirmasi menerima refund.
- Tanggapan penjual (`ACCEPT`/`CONTEST`), deadline otomatis dianggap setuju, konfirmasi bayar refund dengan bukti.
- Panel mediasi admin dengan SLA, keputusan `REFUND_FULL`/`REFUND_PARTIAL`/`REJECT_COMPLAINT`/`MINTA_BUKTI_TAMBAHAN`, paksa/wanprestasi ledger.
- Job: `DISPUTE_SELLER_DEADLINE`, `DISPUTE_ADMIN_SLA_ALERT`, `REFUND_SETTLEMENT_CHECK`, `FINALIZE_DELIVERY_FAILED` (logika di sini, runner di `notifications-worker`).
- Layar APK Pembeli (form komplain, status), APK Penjual (tanggapi), halaman Web Seller dan Web Admin.

## Non-goals
- Ulasan (`BUY-RVW-01`) → `buyer-profile-reviews-privacy`. Perhitungan strike dan blacklist → `fraud-reputation` (di sini hanya meminta kode strike `BUYER_FALSE_CLAIM`, `BUYER_NO_SHOW`, `SELLER_DISPUTE_LOST` `[DERIVED]`, `SELLER_REFUND_DEFAULT`).
- Banding ke admin senior: ditunda ke v1.1 (FRD BUY-DSP-02, frd-review A18).
- Laporan toko dan balasan ulasan (v1.1, FRD §7.8).
- Pemrosesan unggahan (presign, magic-bytes) → `media-upload-pipeline`; change ini hanya memakainya.
- Pengembalian dana non-tunai/escrow: tidak ada di v1 (FRD §7.8).

## Impact
- Pages per role: SELLER: `/seller/disputes`, `/seller/disputes/[id]`; ADMIN (MEDIATOR, SUPER_ADMIN): `/admin/disputes`, `/admin/disputes/[id]`; SUPPORT_VIEWER/OPS_ADMIN: baca saja.
- APIs / events / data: `POST /buyer/orders/{id}/disputes`, `GET /buyer/disputes[/{id}]`, `POST /buyer/disputes/{id}/messages`, `POST /buyer/disputes/{id}/refund/confirm`, `GET /seller/disputes[/{id}]`, `POST /seller/disputes/{id}/respond`, `POST /seller/refunds/{id}/mark-paid`, `GET /admin/disputes[/{id}]`, `POST /admin/disputes/{id}/decision|request-evidence`, `POST /admin/refunds/{id}/mark-defaulted|force`; tabel `disputes`, `dispute_evidence`, `dispute_messages`, `refund_ledger`; event `dispute.opened|responded|decided`, `refund.status_changed` → outbox.
- Modules called: `order-lifecycle-handover` (OrderStateMachine), `media-upload-pipeline`, `notifications-worker` (outbox, runner), `fraud-reputation` (strike), `store-onboarding-kyc` (suspend toko), `platform-foundation` (settings).
- Builds on: `order-lifecycle-handover`, `auth-rbac-isolation`.
- Platforms: web (Playwright), api (Playwright `request`), android (Maestro). Screens: BUYER: form komplain, daftar/detail sengketa, konfirmasi refund; SELLER: tanggapi sengketa.
- E2E scenarios: 5 C, 6 N, 7 E, 6 M (Playwright web/API; Maestro android: C02, C03, N06, E07).

## Risks
- Penyalahgunaan komplain palsu: strike pembeli dan log PIN/GPS untuk mediator.
- Mediator keliru memutus: audit log, catatan wajib, banding di v1.1.
- Unggahan video besar di jaringan lemah: antre ulang di app dan batas ukuran server.
