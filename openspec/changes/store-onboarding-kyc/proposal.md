## Why
Toko fiktif dan manipulasi radius adalah risiko utama marketplace COD hyperlocal. Penjual harus lolos KYC ringan dan persetujuan admin sebelum toko tampil, dan pengaturan jangkauan, jam, ongkir, serta lokasi harus tervalidasi server dan dibatasi pengaturan global. Cakupan FRD: SEL-AUTH-01, SEL-STO-01..05, ADM-STO-01, G11, G3, §3.8.

## What Changes
- ADDED wizard registrasi toko 4 langkah (APK Penjual dan Web `/seller`) dengan draft tersimpan, unggah KYC (KTP, selfie KTP, foto toko), `ktp_hash` unik, validasi `service_areas`, status `PENDING_REVIEW`.
- ADDED pengaturan toko: radius, buka/tutup + jam operasional + auto-tutup, ongkir (FREE/FLAT/TIERED) + minimum order + estimasi siap, penerima notifikasi WA, ubah lokasi dengan re-approval, moderasi profil, heartbeat dan badge "kemungkinan offline".
- ADDED Web Admin manajemen toko: daftar/filter, detail KYC (gambar terlindungi, watermark admin id, URL bertanda tangan 60 dtk), approve/reject/suspend/activate, approval lokasi baru, performa toko, semua aksi ke `admin_audit_logs`.
- Setting baru `[DERIVED]`: `store_location_change_cooldown_days`.

## Non-goals
- Autentikasi, OTP, JWT: milik `auth-rbac-isolation`. Pipeline unggah media (presign/complete/magic-bytes): milik `media-upload-pipeline` (hanya dipakai di sini).
- Perhitungan ongkir saat discovery/checkout: milik `discovery-radius` dan `cart-checkout-cod`; di sini hanya skema dan validasi aturan ongkir.
- Pengiriman WA persetujuan/penolakan: milik `notifications-worker` (di sini hanya membuat baris outbox).
- Penyembunyian alamat pembeli (SEC-27): milik `fraud-reputation`.
- Multi-toko per akun, multi-cabang (FRD §7.8).

## Impact
- Pages per role: SELLER: `/seller/register`, `/seller/store/{profile,radius,hours,fee,location,notifications}`, layar status review; ADMIN (OPS_ADMIN, SUPER_ADMIN): `/admin/stores`, `/admin/stores/[id]`.
- APIs / events / data: `POST /seller/store/onboarding`, `GET/PUT /seller/store`, `PUT /seller/store/{location,radius,open,hours,delivery-fee}`, `POST /seller/heartbeat`, `/admin/stores*` (FRD §6.6, §6.7); tabel `stores`, `store_hours`, `store_documents`, `media_files`, `service_areas`, `admin_audit_logs`; event outbox `toko_disetujui`, `toko_ditolak`; cache `store:{id}:card`, `store:{id}:open`, `seller:seen:{store_id}`.
- Modules called, events published or consumed: `media-upload-pipeline` (presign), `auth-rbac-isolation` (`AuthSeller`, `AuthAdmin`), `notifications-worker` (konsumsi outbox), `gps-integrity` (mock GPS saat menetapkan titik).
- Builds on (accepted specs, active changes): `platform-foundation`, `auth-rbac-isolation`, `media-upload-pipeline`, `gps-integrity`.
- Platforms: web (seller PWA dan admin) dan android (APK Penjual); screens per role: SELLER: onboarding wizard, status review, pengaturan toko.
- E2E scenarios: 10 C, 8 N, 6 E, 5 M (Playwright web/API; Maestro android untuk APK Penjual: C02 saja, wizard + status review)

## Risks
- Foto KTP bocor: bucket privat, URL bertanda tangan 60 dtk, watermark, audit setiap akses.
- Titik toko dimanipulasi: GPS asli (mock ditolak), re-approval admin, cooldown 30 hari.
- Daftar kode provinsi KTP belum bersumber: ditandai `[VERIFY]` di design.md (frd-review A5).
