## Why
Pembeli perlu mengelola profil dan notifikasi, memberi ulasan terverifikasi, dan platform wajib memenuhi UU PDP No. 27/2022: persetujuan berversi, ekspor data, anonimisasi, retensi, kontak DPO, dan minimisasi lokasi (FRD §7.6, gap G14). Kedua APK juga harus memaksa pembaruan saat versi di bawah `min_app_version` (426). FRD: BUY-PRF, BUY-RVW-01, §7.6 (tidak punya id sendiri; diberi id PRV-01..PRV-04 oleh review ini).

## What Changes
- Layar profil, pengaturan notifikasi (`wa_notify`, FCM), pusat bantuan (termasuk kontak DPO), tema, versi aplikasi di APK Pembeli; layar force-update di kedua APK.
- Ulasan: `POST /buyer/orders/{id}/review`, `GET /buyer/stores/{id}/reviews`, agregat rating toko, penyembunyian oleh admin (halaman admin "Ulasan").
- Privasi: persetujuan berversi (`CONSENT_REQUIRED`), ekspor data `/me/export`, job anonimisasi data pengguna, job retensi bukti sengketa dan KYC, aturan minimisasi lokasi, runbook insiden data.

## Non-goals
- CRUD alamat tersimpan: `cart-checkout-cod`.
- `DELETE /me` dan penolakan saat ada order aktif/sengketa: `auth-rbac-isolation` (change ini hanya sisi data).
- Balasan penjual atas ulasan dan laporan toko: ditunda v1.1 (FRD §7.8).
- Banding sengketa ke admin senior: v1.1 (BUY-DSP-02, review A18).
- Arsip log >12 bulan dan housekeeping lain (SYS-05): `notifications-worker`.

## Impact
- Pages per role: BUYER (APK): Profil, Notifikasi, Bantuan, Ulasan, Persetujuan, Force-update; SELLER (APK): Force-update; OPS_ADMIN/SUPER_ADMIN (web): `/admin/reviews`.
- APIs / events / data: `PUT /buyer/profile` [DERIVED], `PUT /buyer/notification-settings` [DERIVED], `PUT /buyer/devices/fcm`, `POST /buyer/orders/{id}/review`, `GET /buyer/stores/{id}/reviews`, `GET/POST /admin/reviews*` [DERIVED], `GET/POST /me/consents` [DERIVED], `POST /me/export`, `GET /me/export/{id}` [DERIVED]; jobs `ANONYMISE_USER`, `EXPORT_USER_DATA`, `PURGE_DISPUTE_EVIDENCE`, `PURGE_KYC` [DERIVED]; tabel `reviews`, `consent_log` [DERIVED], kolom `stores.closed_at` [DERIVED].
- Modules called: auth (`DELETE /me`), notifications-worker (runner jobs), disputes-refunds (retensi bukti), platform-foundation (`/public/config`, settings).
- Builds on: `order-lifecycle-handover`, `store-onboarding-kyc`, `admin-console` (shell menu).
- Platforms: android (Maestro), web admin dan API (Playwright).
- E2E scenarios: 10 C, 7 N, 8 E, 5 M.

## Risks
- Konflik FRD: `gps_integrity_events` menyimpan titik, sedangkan §7.6 membatasi lokasi pada order dan alamat: titik hanya disimpan untuk anomali [ASSUMPTION], diuji E08.
- Anonimisasi harus menjaga integritas transaksi: snapshot order di-scrub, jumlah dipertahankan.
- Kontak DPO dan teks hukum bergantung pemilik: `dpo_contact` [VERIFY].
