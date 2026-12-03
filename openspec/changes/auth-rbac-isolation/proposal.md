## Why
Seluruh sistem COD bergantung pada identitas yang tidak dapat dipalsukan: pembeli, penjual, dan admin harus terisolasi (token, endpoint, APK) agar order fiktif, pembajakan akun, dan akses lintas peran tidak mungkin. FRD mengidentifikasi isolasi hanya lewat `applicationId` sebagai celah (G6), sehingga diperlukan isolasi berlapis L1–L7.

## What Changes
- Auth tiga grup terpisah (`/auth/buyer|seller|admin/*`): OTP WA, registrasi buyer dan akun seller, login, refresh dengan rotasi dan reuse detection, logout, reset password, ganti nomor, hapus akun, `/me`, `/me/sessions` (FRD §6.3).
- Kebijakan password argon2id, JWT EdDSA berklaim `aud/role/app_pkg/did`, lockout progresif, login perangkat baru memakai OTP (SEC-01..05).
- Admin: login email+password, TOTP wajib, kode pemulihan, cookie `HttpOnly` + CSRF, re-auth aksi sensitif (ADM-AUTH-01).
- Matriks RBAC §2.2 beserta extractor `AuthBuyer/AuthSeller/AuthAdmin(perm)`, filter kepemilikan (IDOR), lint rute tanpa extractor, header klien (L1–L7).
- Primitif enkripsi kolom AES-256-GCM (NIK, PIN, TOTP), kebersihan log (SEC-41), batas 3 akun buyer per perangkat dan verifikasi nomor sebelum order (SEC-20).
- Layar auth: Flutter buyer (registrasi, OTP, login, lupa password), Flutter seller (login, lupa password, sesi), web seller login/forgot/sesi, web admin login/mfa.

## Non-goals
- Wizard registrasi toko 4 langkah dan KYC (SEL-AUTH-01): change `store-onboarding-kyc`. Di sini endpoint register seller hanya membuat akun SELLER setelah OTP.
- Verifikasi attestation Play Integrity dan deteksi mock GPS (L5): change `gps-integrity`; di sini hanya titik sambung middleware.
- Strike dan blacklist bisnis (change `fraud-reputation`); di sini hanya pembacaan tabel `blacklists` saat registrasi/login.
- Banding akun suspend (FRD menyebut jalur banding di SEC-22; ditangani `fraud-reputation`).

## Impact
- Pages per role: Buyer APK: GPS gate lalu registrasi, OTP, login, lupa password; Seller APK: login, lupa password, sesi; Web seller: `/seller/login`, `/seller/forgot`, `/seller/account` (sesi); Web admin: `/admin/login`, `/admin/mfa`.
- APIs / events / data: `/auth/*`, `/me`, `/me/sessions`, `DELETE /me`; tabel `users`, `devices`, `refresh_tokens`, `otp_requests`, `blacklists` (baca); Redis `sess:revoked:{jti}`, `user:revoked:{id}`, `login:fail:{account}`, `otp:*`; outbox `otp_verifikasi` ke WA.
- Modules called, events published or consumed: outbox WA (`notifications-worker`) untuk OTP; middleware `integrity` (L5) dari `gps-integrity`; pembacaan order aktif untuk hapus akun.
- Builds on (accepted specs, active changes): `platform-foundation` (envelope, rate limit, settings, DDL).
- Platforms: web (Playwright), api (Playwright `request`), android (Maestro) — dua APK; screens per role: Buyer: 5, Seller: 3 (Screens block di design.md).
- E2E scenarios: 15 C, 13 N, 10 E, 10 M (Playwright web/api; Maestro android untuk C06, C07, M10)

## Risks
- OTP sulit diuji di emulator/CI: kode OTP tetap hanya di `dev`/`test` lewat env `OTP_TEST_CODE` [DERIVED], tidak pernah aktif di `prod` (dijaga tes konfigurasi).
- Lockout dan rate limit memblokir pengguna sah: pesan dan `Retry-After` jelas, jalur reset password tersedia.
- Refresh paralel dapat salah mendeteksi reuse: perilaku E05 didefinisikan (satu menang, satu ditolak) dan klien Flutter/web serialisasi refresh.
