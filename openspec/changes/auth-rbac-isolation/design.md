## Gate 0 decisions

### Actors and role matrix
| Role | Action | Grant/Refuse |
|---|---|---|
| Anonim | `/auth/*` OTP request, register, login, refresh, reset | Grant (rate limit §6.10) |
| BUYER | login via `/auth/buyer/*` | Grant |
| BUYER | login via `/auth/seller/*` atau `/auth/admin/*` | Refuse `403 ROLE_MISMATCH` |
| SELLER | login via `/auth/seller/*` (APK atau web) | Grant |
| SELLER | login via `/auth/buyer/*` | Refuse `403 ROLE_MISMATCH` |
| ADMIN (semua sub-peran) | login via `/auth/admin/*` + TOTP | Grant |
| BUYER/SELLER | `GET /me`, `/me/sessions`, `DELETE /me` (milik sendiri) | Grant (◐) |
| BUYER | rute `/seller/*`, `/admin/*` | Refuse `403 AUDIENCE_MISMATCH` |
| SELLER | rute `/buyer/*`, `/admin/*` | Refuse `403 AUDIENCE_MISMATCH` |
| SUPPORT_VIEWER | mutasi `/admin/*` | Refuse `403 FORBIDDEN_ROLE` |
| OPS_ADMIN / DISPUTE_MEDIATOR | rute di luar izin matriks §2.2 | Refuse `403 FORBIDDEN_ROLE` |
| SUPER_ADMIN | kelola admin, audit log | Grant |

Sub-peran admin dan izin per rute mengikuti §2.2 dan §6.7 (tabel izin di `crates/domain/src/permissions.rs`).

### Data model
Memakai tabel `users`, `devices`, `refresh_tokens`, `otp_requests`, `blacklists` dari `platform-foundation`. Tambahan (migrasi `0010_auth_extras`) [DERIVED]: `admin_recovery_codes(id, user_id, code_hash, used_at)`, `users.reauth_at` (jendela re-auth admin), `user_consents(id, user_id, tos_version, privacy_version, accepted_at)` bila ToS terpisah dari kolom `users.tos_*`. Kunci Redis: `sess:revoked:{jti}`, `user:revoked:{id}`, `login:fail:{account}`, `otp:cool:{phone}`, `otp:cnt:{phone}`. Enkripsi: `crates/services/src/crypto.rs` (AES-256-GCM, `key_version`).

### API / contract table
| Route | Operation | Permission | Notes |
|---|---|---|---|
| POST `/auth/buyer/otp/request` | kirim OTP | anonim | respons seragam |
| POST `/auth/buyer/register` | daftar | anonim | OTP + ToS + device |
| POST `/auth/buyer/login` | login | anonim | `otp_code` bila perangkat baru |
| POST `/auth/buyer/refresh` · `/logout` · `/password/reset` | sesi | refresh/Bearer/anonim | rotasi + reuse detection |
| POST `/auth/seller/otp/request` · `/register` · `/login` · `/refresh` · `/logout` · `/password/reset` | sama untuk seller | | `aud` dari `X-App-Id` |
| POST `/auth/admin/login` · `/mfa/verify` · `/logout` | admin | anonim / mfa_token / cookie | TOTP wajib |
| GET `/me` | profil | Bearer role apa pun | |
| GET/DELETE `/me/sessions`, `/me/sessions/{id}` | sesi | Bearer (milik sendiri) | |
| DELETE `/me` | hapus akun | BUYER/SELLER | anonimisasi |
| PUT `/me/phone` | ganti nomor (OTP ganda) | BUYER/SELLER | [DERIVED] path |
| PUT `/me/password` | ganti password | BUYER/SELLER | cabut sesi lain [DERIVED] path |

### Errors
| Status | Code | Message | Rule |
|---|---|---|---|
| 400 | `VALIDATION_ERROR` | Input tidak valid. | password lemah, nama/nomor salah format |
| 401 | `UNAUTHENTICATED` | Autentikasi diperlukan. | token invalid/dicabut, `app_pkg` mismatch, TOTP salah, re-auth |
| 401 | `TOKEN_REUSE_DETECTED` | Sesi tidak valid. Silakan login ulang. | refresh dipakai ulang |
| 403 | `ROLE_MISMATCH` | Akun ini bukan akun pembeli. / Akun ini bukan akun penjual. | login di endpoint role lain |
| 403 | `AUDIENCE_MISMATCH` | Token tidak berlaku untuk aplikasi ini. | `aud` salah |
| 403 | `FORBIDDEN_ROLE` | Anda tidak memiliki akses. | matriks §2.2 |
| 403 | `ACCOUNT_SUSPENDED` | Akun ditangguhkan. | detail alasan + tanggal |
| 403 | `ACCOUNT_BLACKLISTED` | Akun diblokir. | |
| 403 | `DEVICE_ACCOUNT_LIMIT` | Perangkat ini sudah dipakai oleh 3 akun. | SEC-20 [DERIVED code] |
| 403 | `PHONE_NOT_VERIFIED` | Verifikasi nomor WhatsApp terlebih dahulu. | SEC-20 [DERIVED code] |
| 403 | `CSRF_INVALID` | Token keamanan tidak valid. | admin mutasi [DERIVED code] |
| 404 | `NOT_FOUND` | Data tidak ditemukan. | IDOR |
| 409 | `INVALID_STATE_TRANSITION` | Akun tidak dapat dihapus karena masih ada pesanan aktif atau sengketa. | hapus akun [DERIVED] |
| 422 | `OTP_INVALID` | Kode OTP salah. / Kode OTP kedaluwarsa. | |
| 423 | `OTP_LOCKED` | Terlalu banyak percobaan. Minta kode baru. | 5 salah |
| 423 | `ACCOUNT_LOCKED` | Akun dikunci sementara. Coba lagi 15 menit. | lockout login |
| 429 | `RATE_LIMITED` | Terlalu banyak permintaan. Coba lagi nanti. | OTP cooldown, IP |

### Events
Outbox WA `otp_verifikasi` (Authentication); notifikasi login perangkat baru (FCM/WA) [DERIVED channel]; publish `user:revoked:{id}` saat suspend; audit `admin_audit_logs` untuk login admin gagal/sukses.

### Test data per scenario step
- Pembeli uji: `+62812` + 8 digit acak unik per skenario; password `Uji-Pass-2026!`; `OTP_TEST_CODE=123456` hanya `dev/test`.
- Penjual uji `seller-<id>`; admin uji dibuat lewat `admin:create` dengan secret TOTP tetap untuk test.
- Perangkat: `device_id` UUID baru (E04, N12), 3 akun pada satu `device_id` untuk N12.
- Order aktif `PENDING_SELLER` disemai langsung ke DB untuk N10.
- Origin dan header klien memakai `X-App-Id` tiap aplikasi.

### Design system
- Design reference (ui-ux-pro-max): (gaya bersih v3: Minimalism & Swiss + Soft UI Evolution, kartu berbayangan tanpa garis, satu aksi oranye per layar) `design-system/daridanke/MASTER.md` + `tokens.css` + mockup `design-system/daridanke/mockups.html` bagian #auth (ditambah 2026-12-05 lewat ui-ux-pro-max: A1-A5 pembeli, B1-B2 penjual, W1-W3 web). Implementasi harus sesuai; selisih dengan mockup adalah FAIL, bukan kosmetik. Token Tailwind/ThemeData diturunkan dari `tokens.css`.
- Styling approach: Tailwind CSS (web), tokens di `web/tailwind.config.ts` [PROPOSED]; Flutter `ThemeData` di `lib/core/theme/`. Shared components: `ui/Button`, `ui/Input`, `ui/Modal`, `common/ErrorBanner`, `common/OtpInput`. Reference: tidak ada mock; layout ikut komponen Stepper/Input.

### Pages (web)
| Role | Menu path | Route | Controls seen | Hidden | Refusal on direct URL | Tokens / components used | Breakpoints checked |
|---|---|---|---|---|---|---|---|
| Penjual | Masuk | `/seller/login` | `data-testid=login-phone`, `login-password`, `login-submit` | tautan admin | login akun buyer: "Akun ini bukan akun penjual." | color.primary, spacing.4, ui/Input, ui/Button | mobile 360, tablet 768, desktop 1280 |
| Penjual | Lupa password | `/seller/forgot` | `forgot-phone`, `forgot-otp`, `forgot-new-password` | — | — | ui/Input, common/OtpInput | 360, 768, 1280 |
| Penjual | Akun › Sesi | `/seller/account` | `session-list`, `session-revoke-<id>` | sesi pengguna lain | tanpa login → `/seller/login` | ui/Table, ui/Button | 360, 768 |
| Admin | Masuk | `/admin/login` | `admin-email`, `admin-password`, `admin-login-submit` | — | — | ui/Input, ui/Button | 1280 |
| Admin | MFA | `/admin/mfa` | `admin-totp`, `admin-mfa-submit` | — | tanpa mfa_token → `/admin/login` | common/OtpInput | 1280 |
| Admin | Dashboard (target guard) | `/admin/dashboard` | placeholder dari `admin-console` | — | sesi penjual: "Anda tidak memiliki akses." | common/ErrorBanner | 1280 |

### Screens (mobile only)
| Platform | Role | Screen | Element ids (Semantics identifier) | States | Hidden / refused | Permissions | Offline behaviour |
|---|---|---|---|---|---|---|---|
| android | BUYER | `gps_gate` (dari `gps-integrity`, prasyarat) | `gps_gate_enable_button` | GPS mati/hidup | semua fitur sebelum lolos | ACCESS_FINE_LOCATION | blok sampai GPS aktif |
| android | BUYER | `buyer_register` | `auth_name_input`, `auth_phone_input`, `auth_password_input`, `auth_tos_checkbox`, `auth_request_otp_button`, `auth_go_login_button`, `auth_error_text` | idle/loading/error | akun SELLER: tetap boleh daftar buyer baru | — | tombol nonaktif + banner offline |
| android | BUYER | `buyer_otp` | `auth_otp_input`, `auth_submit_button`, `auth_resend_button`, `auth_error_text`, `auth_back_button` | idle/locked/expired | — | — | idem |
| android | BUYER | `buyer_login` | `auth_phone_input`, `auth_password_input`, `auth_otp_input` (perangkat baru), `auth_submit_button`, `auth_error_text`, `auth_go_forgot_button`, `auth_go_register_button` | idle/locked/suspended | pesan ROLE_MISMATCH | — | idem |
| android | BUYER | `buyer_forgot` | `auth_phone_input`, `auth_otp_input`, `auth_new_password_input`, `auth_submit_button`, `auth_error_text`, `auth_back_button` | idle/sent | — | — | idem |
| android | BUYER | `buyer_home` | `home_buyer`, `auth_logout_button` | — | tanpa token → login | — | cache terakhir |
| android | SELLER | `seller_login` | `auth_phone_input`, `auth_password_input`, `auth_otp_input` (perangkat baru), `auth_submit_button`, `auth_error_text`, `auth_go_forgot_button` | idle/locked/suspended | akun BUYER ditolak | — | banner offline |
| android | SELLER | `seller_forgot` | `auth_phone_input`, `auth_otp_input`, `auth_new_password_input`, `auth_submit_button`, `auth_error_text`, `auth_back_button` | idle/sent | — | — | idem |
| android | SELLER | `seller_sessions` | `session_list`, `session_revoke_button` (satu per sesi lain), `auth_error_text` | empty/list | sesi orang lain | — | idem |
| android | SELLER | `seller_home` | `seller_home`, `auth_go_sessions_button`, `auth_logout_button` | — | tanpa token → login | — | — |

### Device journey (mobile only)
1. Pembeli baru membuka APK Pembeli (emulator, lokasi dev), melewati GPS gate, membuka `buyer_register`, mengisi nama/nomor/password, centang ToS, meminta OTP, memasukkan `123456`, dan harus melihat `home_buyer`.
2. Penjual membuka APK Penjual, login dengan akun seed, dan harus melihat `seller_home`.
3. Akun penjual login di APK Pembeli dan harus melihat "Akun ini bukan akun pembeli." di `auth_error_text`, tetap di `buyer_login`.

### Build & release (mobile only)
| Flavor / scheme | App id | Backend URL | Signing source | Artifact (APK/AAB IPA) | Channel (internal / store / TestFlight) |
|---|---|---|---|---|---|
| `dev` buyer | `com.daridanke.buyer` | `--dart-define=API_BASE_URL` ke backend throwaway | debug keystore lokal | `flutter build apk --debug --flavor dev` (APK) | emulator Maestro |
| `dev` seller | `com.daridanke.seller` | idem | debug keystore lokal | idem (APK) | emulator Maestro |
| `prod` buyer / seller | masing-masing | `https://api.daridanke.id/api/v1` | `buyer.jks` / `seller.jks` dari CI secrets (L1 keystore berbeda) | AAB | Play internal track (at owner's go) |

iOS: di luar cakupan v1 (FRD §7.8); tidak ada sel iOS.

### Browser journey
1. Penjual membuka `/seller/login`, memasukkan kredensial benar, dan harus melihat `/seller/dashboard`.
2. Penjual membuka `/seller/login` dengan akun pembeli, dan harus melihat "Akun ini bukan akun penjual."
3. Penjual membuka `/admin/dashboard` langsung, dan harus melihat "Anda tidak memiliki akses."
4. Admin login email+password lalu TOTP di `/admin/mfa`, dan harus masuk `/admin/dashboard` dengan cookie `HttpOnly`.
5. Admin memasukkan TOTP salah dan harus melihat pesan galat id-ID tanpa sesi.

### E2E scenarios
Runner: Playwright (project `web` untuk halaman, project `api` dengan `request` fixture), Maestro untuk Android (`.maestro/flows/auth-rbac-isolation/<id>.yaml`), `cargo test` untuk C10, E10, M04, M06.

| Id | Type | Platform | Role | Page / screen | Steps | Expected | API/DB state | Data |
|---|---|---|---|---|---|---|---|---|
| auth-rbac-isolation-C01 | common | api | BUYER | register | OTP lalu register | akun ACTIVE + token | tos tersimpan | nomor unik |
| auth-rbac-isolation-C02 | common | api | BUYER | login | login benar | access 900 dtk | refresh terikat device | akun uji |
| auth-rbac-isolation-C03 | common | api | BUYER | refresh | refresh sekali | token baru, lama used | used_at terisi | akun uji |
| auth-rbac-isolation-C04 | common | web | SELLER | `/seller/login` | login | `/seller/dashboard` | aud web | seller uji |
| auth-rbac-isolation-C05 | common | web | ADMIN | `/admin/login`,`/admin/mfa` | email+pw+TOTP | `/admin/dashboard`, cookie HttpOnly | sesi 8 jam | admin uji |
| auth-rbac-isolation-C06 | common | android | BUYER | `buyer_register` | alur journey 1 | `home_buyer` | akun ACTIVE | nomor unik |
| auth-rbac-isolation-C07 | common | android | SELLER | `seller_login` | login seed | `seller_home` | aud seller | seller seed |
| auth-rbac-isolation-C08 | common | api | BUYER | reset | OTP + password baru | login lama gagal | sesi dicabut | akun uji |
| auth-rbac-isolation-C09 | common | api | SELLER | sesi | cabut sesi lain | refresh sesi itu gagal | revoked_at | 2 device |
| auth-rbac-isolation-C10 | common | api | sistem | hash | simpan password | argon2id m=65536 t=3 p=1 | — | password uji |
| auth-rbac-isolation-C11 | common | api | BUYER | JWT | login, decode | klaim lengkap | — | akun uji |
| auth-rbac-isolation-C12 | common | api | semua | `/me` | GET /me per role | profil sendiri | — | 3 akun |
| auth-rbac-isolation-C13 | common | api | BUYER | ganti nomor | OTP lama+baru | nomor baru | sesi lain dicabut | 2 nomor |
| auth-rbac-isolation-C14 | common | api | SELLER | ganti password | PUT /me/password | sesi lain tidak bisa refresh | revoked | 2 device |
| auth-rbac-isolation-C15 | common | api | ADMIN | recovery code | login dengan kode pemulihan | berhasil, kode terpakai | used_at | admin uji |
| auth-rbac-isolation-N01 | negative | api | BUYER | OTP | kode salah | `OTP_INVALID` | tanpa akun | nomor unik |
| auth-rbac-isolation-N02 | negative | api | BUYER | OTP | 5 salah | `OTP_LOCKED` | OTP terkunci | nomor unik |
| auth-rbac-isolation-N03 | negative | api | BUYER | login | 5 gagal | `ACCOUNT_LOCKED` | locked_until | akun uji |
| auth-rbac-isolation-N04 | negative | api | BUYER | seller login | kredensial buyer | `ROLE_MISMATCH` | tanpa token | akun buyer |
| auth-rbac-isolation-N05 | negative | api | BUYER | login | akun SUSPENDED | `ACCOUNT_SUSPENDED` | — | akun suspend |
| auth-rbac-isolation-N06 | negative | api | BUYER | register | nomor blacklist | `ACCOUNT_BLACKLISTED` | tanpa akun | hash blacklist |
| auth-rbac-isolation-N07 | negative | api | BUYER | refresh | pakai ulang | `TOKEN_REUSE_DETECTED` | family dicabut | token lama |
| auth-rbac-isolation-N08 | negative | api | BUYER | `/seller/orders` | token buyer | `AUDIENCE_MISMATCH` | — | akun buyer |
| auth-rbac-isolation-N09 | negative | api | BUYER | register | password "password" | `VALIDATION_ERROR` | tanpa akun | — |
| auth-rbac-isolation-N10 | negative | api | BUYER | `DELETE /me` | order aktif | `INVALID_STATE_TRANSITION` | akun utuh | order seed |
| auth-rbac-isolation-N11 | negative | web | ADMIN | `/admin/mfa` | TOTP salah | pesan "Kode verifikasi salah." | tanpa sesi | admin uji |
| auth-rbac-isolation-N12 | negative | api | BUYER | register | akun ke-4 satu device | `DEVICE_ACCOUNT_LIMIT` | akun tidak dibuat | 3 akun |
| auth-rbac-isolation-N13 | negative | api | BUYER | guard order | tanpa verifikasi | `PHONE_NOT_VERIFIED` | tanpa order | akun belum verifikasi |
| auth-rbac-isolation-E01 | edge | api | BUYER | OTP | kode di detik 301 | `OTP_INVALID` kedaluwarsa | tanpa akun | Clock maju |
| auth-rbac-isolation-E02 | edge | api | BUYER | OTP | minta lagi <60 dtk | `RATE_LIMITED` | OTP baru tidak dibuat | nomor unik |
| auth-rbac-isolation-E03 | edge | api | BUYER | register | nomor milik SELLER | akun buyer terpisah | 2 akun | seller seed |
| auth-rbac-isolation-E04 | edge | api | BUYER | login | device baru | minta OTP | token hanya setelah OTP | device baru |
| auth-rbac-isolation-E05 | edge | api | BUYER | refresh | 2 paralel | 1 sukses, 1 reuse | family dicabut | token sama |
| auth-rbac-isolation-E06 | edge | api | BUYER | register | 08… dan +62… | ternormalisasi sama | 1 `phone_e164` | format campur |
| auth-rbac-isolation-E07 | edge | api | BUYER | `DELETE /me` | tanpa order aktif | dianonimkan | status DELETED | akun uji |
| auth-rbac-isolation-E08 | edge | api | BUYER | logout | pakai access lama | `UNAUTHENTICATED` | jti dicabut | akun uji |
| auth-rbac-isolation-E09 | edge | api | anonim | OTP | nomor ada vs tidak ada | respons identik | — | 2 nomor |
| auth-rbac-isolation-E10 | edge | api | sistem | enkripsi | rotasi kunci | nilai utuh | key_version 2 | kunci uji |
| auth-rbac-isolation-M01 | mischief | api | BUYER/SELLER | IDOR | objek/sesi orang lain | `NOT_FOUND` | data B utuh | 2 akun |
| auth-rbac-isolation-M02 | mischief | api | BUYER | header | `X-App-Id` seller | `UNAUTHENTICATED` | — | token buyer |
| auth-rbac-isolation-M03 | mischief | api | ADMIN | CSRF | mutasi tanpa token | `CSRF_INVALID` | tanpa perubahan | admin uji |
| auth-rbac-isolation-M04 | mischief | api | developer | CI | rute tanpa extractor | lint gagal | — | rute uji |
| auth-rbac-isolation-M05 | mischief | api | SUPPORT_VIEWER | `/admin/settings` | PUT | `FORBIDDEN_ROLE` | setting tetap | admin viewer |
| auth-rbac-isolation-M06 | mischief | api | sistem | log | scan log | tanpa rahasia | — | alur auth |
| auth-rbac-isolation-M07 | mischief | web | SELLER | `/admin/dashboard` | URL langsung | halaman penolakan | tanpa data | seller uji |
| auth-rbac-isolation-M08 | mischief | api | semua | matriks | role × rute | sesuai §2.2 | — | 6 role |
| auth-rbac-isolation-M09 | mischief | api | penyerang | JWT | alg none/kid asing | `UNAUTHENTICATED` | — | token palsu |
| auth-rbac-isolation-M10 | mischief | android | SELLER | `buyer_login` | akun seller di APK buyer | "Akun ini bukan akun pembeli." | tanpa token | seller seed |

Berkas rencana: `e2e/tests/auth-rbac-isolation/<id>.spec.ts` (Playwright), `.maestro/flows/auth-rbac-isolation/auth-rbac-isolation-C06.yaml`, `-C07.yaml`, `-M10.yaml`, `backend/tests/auth_*.rs`.

### Open questions
None. (Kode galat `DEVICE_ACCOUNT_LIMIT`, `PHONE_NOT_VERIFIED`, `CSRF_INVALID` dan path `/me/phone`, `/me/password` ditetapkan sebagai [DERIVED] dan dicatat di frd-rows.md; `PLAY_INTEGRITY_CERT_SHA256_*` [VERIFY] A8 ditutup di `gps-integrity`.)
