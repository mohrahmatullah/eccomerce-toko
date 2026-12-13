# Autentikasi, role, dan isolasi (auth-rbac-isolation)

Rujukan: FRD §2 dan §3.7, `openspec/changes/auth-rbac-isolation/`. Semua pesan dan kode galat mengikuti katalog di `backend/crates/api/src/error.rs`.

## 1. Lapisan pertahanan (FRD §2.3)

| Lapis | Mekanisme | Penegakan di kode | Tes |
|---|---|---|---|
| L1 Package ID | `com.daridanke.buyer` / `com.daridanke.seller`, keystore berbeda | Build Flutter (belum ada, lihat 8m) | belum |
| L2 Endpoint terpisah | `/auth/buyer/*`, `/auth/seller/*`, `/auth/admin/*`; login lintas role `403 ROLE_MISMATCH` | `routes/auth_*.rs`, `routes/auth_common.rs` | N03, E03 |
| L3 JWT claims | `iss, sub, aud, role, app_pkg, did, jti, iat, exp` (15 mnt, EdDSA); daftar klaim dikunci tes | `services/src/auth.rs`, `extract.rs::Authenticated` | `auth_tokens`, N08, M09 |
| L4 Header klien | `X-App-Id`, `X-App-Version`, `X-Device-Id`; hanya defense in depth | `extract.rs`, `middleware/app_version.rs` | N08 |
| L5 App Attestation | Play Integrity | belum (change `gps-integrity`) | belum |
| L6 Route guard | Grup `/buyer`, `/seller`, `/admin`, `/me` hanya memuat handler ber-extractor; lint CI gagal tertutup | `api/src/route_guard.rs`, `api lint:routes`, `scripts/check.sh` | M04 (`auth_route_guard_lint`) |
| L7 Kepemilikan objek | Query selalu menyaring `user_id`/`buyer_id`/`store_id` pemanggil; objek orang lain `404` | repositori `db`/`services` | M01 |

Urutan pemeriksaan di grup terproteksi: tanpa kredensial `401 UNAUTHENTICATED`; token sah milik aplikasi lain `403 AUDIENCE_MISMATCH`; role admin kurang `403 FORBIDDEN_ROLE`; objek milik orang lain `404 NOT_FOUND`.

## 2. Sesi dan token

- **Access token**: JWT EdDSA, 15 menit. Dicabut per perangkat lewat `devices.session_valid_after` (token dengan `iat` lebih lama ditolak), refresh token masih hidup, dan akun `ACTIVE`. Logout juga menulis `sess:revoked:{jti}` di Redis sebagai jalur cepat.
- **Refresh token**: opaque 256-bit, disimpan sebagai SHA-256, rotasi tiap pakai, pemakaian ulang mencabut seluruh keluarga (`TOKEN_REUSE_DETECTED`). Masa berlaku 30 hari (buyer/seller), 8 jam (admin).
- **Perangkat baru**: login memicu OTP (`202`, lalu ulang dengan `otp_code`). Maksimum akun pembeli per perangkat dari setting `device_max_buyer_accounts` ([DERIVED], `DEVICE_ACCOUNT_LIMIT`).
- **Kunci**: lockout progresif per akun (`login_*` di `system_settings`); OTP HMAC dengan cooldown per nomor+tujuan dan batas laju fail-closed.

## 3. Admin (cookie + TOTP + CSRF)

1. `POST /auth/admin/login` (email + password) mengembalikan `mfa_token` stateless; login pertama mendaftarkan TOTP (rahasia terenkripsi AES-GCM dengan KEK keyring) dan menerbitkan kode pemulihan.
2. `POST /auth/admin/mfa/verify` (TOTP RFC 6238 atau kode pemulihan; satu langkah waktu tidak dapat dipakai dua kali) membuat sesi: cookie `ddk_admin` (`HttpOnly; Secure; SameSite=Strict`) dan `ddk_csrf`.
3. Metode non-GET wajib header `X-CSRF-Token` (HMAC per sesi), kalau tidak `403 CSRF_INVALID`.
4. Aksi sensitif (mis. ubah setting) butuh re-auth (`POST /auth/admin/reauth`) dalam jendela `admin_reauth_window_sec`, kalau tidak `REAUTH_REQUIRED`.
5. Semua aksi admin menulis `admin_audit_logs` (append-only).

Cookie admin bukan kredensial di `/buyer/*` dan `/seller/*` (401), dan token Bearer ditolak di `/admin/*` (`AUDIENCE_MISMATCH`).

## 4. Matriks izin admin (FRD §2.2)

Sumber tunggal: `backend/crates/domain/src/permissions.rs` (`can(role, permission)`), dikunci unit test dan E2E M08/C12. Handler memanggil `auth.require(Permission::…)`.

| Izin | SUPER_ADMIN | OPS_ADMIN | DISPUTE_MEDIATOR | SUPPORT_VIEWER |
|---|---|---|---|---|
| ViewOrders, ViewNotificationLog | ya | ya | ya | ya |
| ForceCancelOrder | ya | ya | ya | tidak |
| DecideDispute | ya | tidak | ya | tidak |
| ManageStores | ya | ya | tidak | tidak |
| ManageUsers | ya | ya | ya | tidak |
| ManageCatalogMeta | ya | ya | tidak | tidak |
| SettingsWrite, ManageAdmins, ViewAuditLog | ya | tidak | tidak | tidak |

Admin dibuat hanya lewat CLI operator: `api admin:create --email <email>` (password diminta interaktif).

## 5. Log

Kode tidak menulis password, OTP, token, atau NIK ke log (dipindai oleh `backend/tests/auth_log_hygiene.rs`). Subscriber produksi dibungkus `api::redact::Redacting` sebagai jaring pengaman terakhir; ini bukan izin untuk mencatat rahasia.

## 6. Konfigurasi

Variabel baru ada di `backend/.env.example`: `OTP_HMAC_SECRET`, `OTP_TEST_CODE` (hanya dev/test; proses menolak start bila `APP_ENV=prod` dan variabel ini terisi), `JWT_SIGNING_KEYS`, `JWT_CURRENT_KID`, `JWT_ISSUER`, `KEK_KEYS`, `KEK_CURRENT`, `TOS_VERSION`, `APP_ENV`.

## Web (`web/`)
- Browser memanggil API lewat proxy same-origin `/api/*` (`web/src/routes/api/[...path]`), sehingga cookie admin (`HttpOnly; Secure; SameSite=Strict`) jatuh ke origin web. `API_URL` dibaca dari environment. IP klien yang diteruskan ke API (`X-Forwarded-For`, dasar limit per-IP dan fraud) selalu dihitung server dari `getClientAddress()` (`ADDRESS_HEADER`/`XFF_DEPTH`); XFF kiriman klien diabaikan.
- CSP `/seller` membatasi `connect-src` ke `'self'`. Unggahan KYC/foto memakai presigned POST langsung ke storage, jadi env web `UPLOAD_ORIGIN` (origin storage, mis. `https://media.example.com`) wajib diisi di lingkungan yang memakai web penjual; tanpa itu unggahan diblokir peramban.
- Penjual: token di `localStorage` (`ddk_session`), `X-App-Id: web-seller`; satu kali refresh otomatis saat 401. Grup `/seller` dirender di peramban (`ssr = false`) dan mengarahkan ke `/seller/login` tanpa token.
- Admin: `hooks.server.ts` memvalidasi cookie lewat `GET /me` (`X-App-Id: web-admin`); sesi tidak sah (termasuk sesi penjual) mendapat `403 Anda tidak memiliki akses.` dari `admin/+layout.server.ts`. `mfa_token` hanya di `sessionStorage` tab itu.
- Tipe API dibangkitkan dari `openapi/openapi.json`: `cd web && npm run gen:api`.
