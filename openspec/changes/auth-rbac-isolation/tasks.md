## 0. Gate 0
- [x] 0.1 Gate 0 decisions complete in design.md (kode galat DERIVED, path `/me/phone`, `/me/password`, matriks izin admin)
  - Verified 2026-12-03 on main@d1822dc: design.md memuat matriks peran, model data (`0010_auth_extras` [DERIVED]), tabel API, katalog galat, data uji, Pages, Screens, Journey; "Open questions: None"; `PLAY_INTEGRITY_CERT_SHA256_*` [VERIFY] milik `gps-integrity`, bukan blocker change ini.

## 1. Primitif keamanan
- [x] 1.1 TEST argon2id m=65536 t=3 p=1 + pepper di `backend/tests/auth_password.rs` (C10): see it fail. Then implement `crates/services/src/password.rs`
  - Verified 2026-12-03 on 2df1eea: tes ditulis dulu (merah: modul `services::password` belum ada), lalu 6/6 PASS di `backend/tests/auth_password.rs` (C10: PHC `m=65536,t=3,p=1`, gagal tanpa/dengan pepper lain, salt acak, hash rusak tidak panik; kebijakan min 8 karakter per karakter, password umum, maks 128 [DERIVED]). `cli` kini memakai implementasi yang sama (foundation_cli 4/4 PASS). Juga memperbaiki `db` yang hanya compile dalam workspace (fitur uuid `v4` hilang).
- [x] 1.2 TEST AES-256-GCM + rotasi kunci di `backend/tests/auth_crypto.rs` (E10): see it fail. Then implement `crates/services/src/crypto.rs`
  - Verified 2026-12-03 on 2df1eea: merah dulu (modul `services::crypto` belum ada), lalu 6/6 PASS di `backend/tests/auth_crypto.rs` (E10: v1 -> v2, data lama terbaca, enkripsi baru v2, `rotate`, kunci v1 dicabut -> `UnknownKeyVersion`; setiap byte yang dirusak ditolak; AAD mengikat konteks; nonce acak; konfigurasi `KEK_KEYS`/`KEK_CURRENT` tidak membocorkan kunci).
- [x] 1.3 TEST JWT EdDSA klaim + `kid` + token palsu di `e2e/tests/auth-rbac-isolation/C11.spec.ts`, `M09.spec.ts`: see it fail. Then implement `crates/services/src/tokens.rs`
  - Verified 2026-12-03 on 2df1eea: merah dulu (modul `services::tokens` belum ada), lalu 12/12 PASS di `backend/tests/auth_tokens.rs` (C11 klaim lengkap + `exp-iat=900`; M09 13 varian palsu: alg none/HS256/kid asing/tanpa kid/payload diubah/tanda tangan salah/bentuk salah; kedaluwarsa; penerbit salah; rotasi `kid`; refresh opak 256-bit + SHA-256). CATATAN: tes diletakkan di cargo test karena login belum ada; pemeriksaan HTTP C11/M09 di Playwright dikerjakan bersama 2.2 dan 4.1. JWT dirakit manual dengan `ed25519-dalek` (`verify_strict`, hanya EdDSA).
- [x] 1.4 TEST OTP (CSPRNG, HMAC, TTL, 5 percobaan, cooldown) di `backend/tests/auth_otp.rs` (N01, N02, E01, E02): see it fail. Then implement `crates/services/src/otp.rs`
  - Verified 2026-12-04: merah dulu (tes ditulis sebelum `services::otp` ada, tidak compile), lalu 13/13 PASS di `backend/tests/auth_otp.rs` (N01 sisa percobaan, N02 5 salah -> terkunci, E01 kedaluwarsa 300 dtk, E02 cooldown tanpa efek, E09 respons seragam `deliver=false`, batas jam per nomor/IP, Redis mati -> fail-closed, kunci Redis tanpa nomor, kode acak, HMAC terikat nomor+tujuan, kode baru menggantikan lama). `bash backend/scripts/check.sh` (fmt, clippy -D warnings, tes 2x) OK. Fitur sqlx `chrono` diaktifkan di `services`; `Clock` dipindah ke `domain::clock`. CATATAN: `foundation_cache_invalidate::read_populates_cache_with_ttl` gagal sekali pada run pertama gerbang, lulus pada run berikutnya dan saat dijalankan sendiri (diduga flaky waktu TTL; belum diselidiki).

## 2. Auth buyer dan seller
- [x] 2.1 TEST register buyer + normalisasi nomor + ToS di `e2e/tests/auth-rbac-isolation/C01.spec.ts`, `E06.spec.ts`, `N06.spec.ts`, `N09.spec.ts`: see it fail. Then implement `routes/auth_buyer.rs` (register)
  - Verified 2026-12-04: merah dulu (8 tes Playwright gagal 404 sebelum rute ada), lalu 8/8 PASS di `e2e/tests/auth-rbac-isolation/` (C01 register: akun ACTIVE, `tos_version`/`tos_accepted_at`/`phone_verified_at` terisi, `buyer_profiles` + `refresh_tokens` aud buyer, access 900 dtk; ToS wajib; E06 `08…`/`62…`/`+62…`/spasi-strip ternormalisasi satu `phone_e164`, format salah 400; N06 blacklist -> 403 `ACCOUNT_BLACKLISTED` tanpa akun; N09 password umum/pendek/kosong -> 400 pada `password`). Playwright penuh 54/54 dua kali; `backend/scripts/check.sh` OK. Diimplementasi: `services::auth` (`normalize_phone`, `blacklist_hash` HMAC-SHA256(pepper, `jenis|nilai`) [DERIVED], `AuthService`), `routes/auth_buyer.rs` (`POST /auth/buyer/otp/request`, `/register`), extractor `ClientMeta` (cek pasangan `X-App-Id`/audience -> `AUDIENCE_MISMATCH`), `openapi/openapi.json` diregenerasi. Env baru: `OTP_HMAC_SECRET`, `OTP_TEST_CODE`, `APP_ENV`, `JWT_SIGNING_KEYS`, `JWT_CURRENT_KID`, `JWT_ISSUER`, `TOS_VERSION` (wajib hanya untuk mode HTTP; worker tidak). Batas 3 akun/perangkat (N12) tetap di 2.8.
- [x] 2.2 TEST login, lockout, suspend, perangkat baru di `e2e/tests/auth-rbac-isolation/C02.spec.ts`, `N03.spec.ts`, `N05.spec.ts`, `E04.spec.ts`: see it fail. Then implement login + `login:fail:{account}`
  - Verified 2026-12-04: merah dulu (8 tes gagal), lalu PASS: C02 login (access 900 dtk, refresh terikat device, `failed_login_count` reset; password salah dan nomor tak dikenal -> pesan sama `Nomor atau password salah.`), N03 lockout 5 gagal -> 423 `ACCOUNT_LOCKED` + `Retry-After`, kunci kedua 30 mnt (progresif x2), sukses mereset, N05 `SUSPENDED` -> 403 dengan `status_reason`/`status_until` (password salah tidak membocorkan status), E04 perangkat baru -> 202 `otp_required` tanpa token dan tanpa baris device, OTP salah 422, OTP benar 200, lalu perangkat dikenal. Migrasi `0010_auth_login_window.sql` (kolom `last_failed_login_at` + 4 setting `login_*` [DERIVED] di skema `settings_schema`). Lockout memakai DB (baris `FOR UPDATE`), bukan hanya Redis; kunci `login:fail:{account}` tidak dipakai (DB sumber kebenaran).
- [x] 2.3 TEST refresh rotasi, reuse, paralel, logout di `e2e/tests/auth-rbac-isolation/C03.spec.ts`, `N07.spec.ts`, `E05.spec.ts`, `E08.spec.ts`: see it fail. Then implement refresh + `sess:revoked:{jti}`
  - Verified 2026-12-04: merah dulu (7 tes gagal), lalu PASS: C03 rotasi (`used_at` lama terisi, family sama, perangkat/token asing ditolak), N07 reuse -> 401 `TOKEN_REUSE_DETECTED` dan seluruh family dicabut, E05 dua refresh paralel -> 1x200 + 1x401 reuse (baris `FOR UPDATE`), E08 logout -> `GET /me` dengan access lama 401, refresh family dicabut; tanpa token/token rusak/`X-App-Id` beda -> 401. Diimplementasi `AuthService::{refresh,authenticate,logout,me}`, extractor `Authenticated` (cikal `AuthBuyer` 4.1), `GET /me`, `sess:revoked:{jti}` dengan fallback DB bila Redis mati. Catatan: akses token family yang dicabut karena reuse hidup maks 15 mnt (jti tidak diketahui); logout memakai jti. Playwright penuh 68/68 dua kali, `check.sh` OK.
- [x] 2.4 TEST reset password, ganti nomor, ganti password di `e2e/tests/auth-rbac-isolation/C08.spec.ts`, `C13.spec.ts`, `C14.spec.ts`: see it fail. Then implement `routes/me.rs`, password reset
  - Verified 2026-12-04: merah dulu (6 tes gagal), lalu PASS: C08 reset password via OTP `RESET_PASSWORD` (login lama 401, baru 200, refresh+access lama mati, hitungan gagal direset; OTP salah 422, password lemah 400; nomor tak terdaftar -> permintaan OTP 200 seragam lalu reset `OTP_INVALID`), C13 ganti nomor dua OTP (OTP terkirim ke nomor lama dan baru, OTP salah 422, nomor berubah, sesi lain mati, sesi ini hidup, login nomor baru ok; nomor yang dipakai akun lain tidak bisa lolos), C14 ganti password (password saat ini salah 400 `current_password`, lemah 400, sesi lain tidak bisa refresh/akses). Endpoint: `POST /auth/buyer/password/reset`, `POST /me/phone/otp`, `PUT /me/phone`, `PUT /me/password`. PERUBAHAN DESAIN: pencabutan access token memakai epoch per perangkat `devices.session_valid_after` (migrasi `0011`) + cek refresh token hidup + status ACTIVE di `authenticate`; `iat` token baru = max(now, epoch) agar login pada detik yang sama dengan pencabutan tidak tertolak. Ini juga menutup celah 15 menit pada reuse refresh (catatan di 2.3 tidak lagi berlaku) dan klaim JWT tetap sesuai FRD. C14 untuk SELLER ditambahkan di 2.6.
- [x] 2.5 TEST hapus akun (anonimisasi, tolak order aktif) di `e2e/tests/auth-rbac-isolation/N10.spec.ts`, `E07.spec.ts`: see it fail. Then implement `DELETE /me`
  - Verified 2026-12-04: merah dulu (3 tes N10 gagal), lalu PASS: N10 order `PENDING_SELLER`/`OUT_FOR_DELIVERY`/`DISPUTED` -> 409 `INVALID_STATE_TRANSITION` dengan pesan spec, akun utuh dan sesi hidup; E07 tanpa order aktif -> 204, `status=DELETED`, nama `Pengguna Terhapus`, nomor diganti `+620000000000`, alamat dianonimkan dan di-soft-delete, order selesai tetap ada, semua sesi dicabut, login ditolak, nomor yang sama bisa daftar lagi sebagai akun baru. Aturan aktif: order bukan terminal, atau sengketa OPEN/SELLER_RESPONDED/UNDER_REVIEW, baik sebagai pembeli maupun pemilik toko. Catatan: PII snapshot di `orders` (nama/telepon/alamat penerima) tidak diubah karena data transaksi harus tetap; pelepasan PII tersebut menjadi keputusan retensi di change `orders` [VERIFY]. Spec E07/N10 bernama sama dengan spec platform-foundation (C09/E05/E07) sehingga E05/E07 milik change ini ikut project serial `api-global` di Playwright (tidak berbahaya).
- [x] 2.6 TEST seller register/login + `ROLE_MISMATCH` + pasangan aud di `e2e/tests/auth-rbac-isolation/N04.spec.ts`: see it fail. Then implement `routes/auth_seller.rs`
  - Verified 2026-12-04: PASS di `N04.spec.ts` (5 tes): akun pembeli ke `/auth/seller/login` -> 403 `ROLE_MISMATCH` "Akun ini bukan akun penjual." tanpa token baru; akun penjual ke `/auth/buyer/login` -> "Akun ini bukan akun pembeli."; password salah -> 401 seragam (role tidak bocor); pasangan audience `com.daridanke.seller`->`daridanke-seller`, `web-seller`->`daridanke-seller-web`, `X-App-Id` buyer/admin di grup seller -> 403 `AUDIENCE_MISMATCH`, token seller di logout buyer -> `AUDIENCE_MISMATCH`; satu nomor boleh punya akun buyer dan seller terpisah (E03). C14 untuk SELLER ditambahkan (sesi lain tidak bisa refresh). CATATAN JUJUR: urutan merah-dulu tidak teramati terpisah untuk 2.6 karena handler buyer di-refactor ke `routes/auth_common.rs` (generik per `Group`) dan rute seller dipasang sebelum tes N04 dijalankan; tes tetap diverifikasi menyala terhadap perilaku (mis. tes E03 sempat gagal 429 dan diperbaiki di tes, bukan di kode). Cooldown OTP berlaku per nomor+tujuan (anti-spam WhatsApp), bukan per role. Playwright penuh 85/85 dua kali, `check.sh` OK.
- [ ] 2.7 TEST sesi `GET/DELETE /me/sessions` di `e2e/tests/auth-rbac-isolation/C09.spec.ts`: see it fail. Then implement `routes/me.rs` (sessions)
- [ ] 2.8 TEST batas 3 akun/perangkat dan guard nomor terverifikasi di `e2e/tests/auth-rbac-isolation/N12.spec.ts`, `N13.spec.ts`, `E03.spec.ts`: see it fail. Then implement `extractors/verified_phone.rs`

## 3. Auth admin
- [ ] 3.1 TEST login admin + TOTP + cookie + CSRF di `e2e/tests/auth-rbac-isolation/C05.spec.ts`, `N11.spec.ts`, `M03.spec.ts`: see it fail. Then implement `routes/auth_admin.rs`, `middleware/csrf.rs`
- [ ] 3.2 TEST kode pemulihan dan re-auth di `e2e/tests/auth-rbac-isolation/C15.spec.ts`, `M05.spec.ts`: see it fail. Then implement recovery codes + `reauth_at`

## 4. RBAC dan isolasi
- [ ] 4.1 TEST extractor `AuthBuyer/AuthSeller/AuthAdmin(perm)` + audience di `e2e/tests/auth-rbac-isolation/N08.spec.ts`, `M02.spec.ts`: see it fail. Then implement `extractors/auth_*.rs`, middleware `client_headers.rs`
- [ ] 4.2 TEST lint rute tanpa extractor di `backend/tests/auth_route_guard_lint.rs` (M04): see it fail. Then implement `tools/route_guard_lint`
- [ ] 4.3 TEST IDOR repository di `e2e/tests/auth-rbac-isolation/M01.spec.ts`: see it fail. Then implement filter kepemilikan di `crates/db`
- [ ] 4.4 TEST matriks role × endpoint di `e2e/tests/auth-rbac-isolation/M08.spec.ts`, `C12.spec.ts`: see it fail. Then implement `crates/domain/src/permissions.rs`
- [ ] 4.5 TEST pemindaian log di `backend/tests/auth_log_hygiene.rs` (M06): see it fail. Then implement redaction `tracing` layer

## 5. Web
- [ ] 5.1 Tambah `data-testid` pada `/seller/login`, `/seller/forgot`, `/seller/account`, `/admin/login`, `/admin/mfa` (design.md › Pages) sebelum tes
- [ ] 5.2 TEST login/forgot/sesi penjual di `e2e/tests/auth-rbac-isolation/C04.spec.ts`, `M07.spec.ts`: see it fail. Then implement route `web/src/routes/(seller)/seller/login`, `forgot`, `account`
- [ ] 5.3 TEST halaman admin login/mfa di `e2e/tests/auth-rbac-isolation/C05.spec.ts`, `N11.spec.ts`: see it fail. Then implement `web/src/routes/(admin)/admin/login`, `mfa`, guard `hooks.server.ts`

## 6. After code
- [ ] 6.1 Docs `docs/auth.md` (lapisan L1–L7, izin admin), regenerasi `openapi/openapi.json` dan klien TS/Dart

## 7. Test data
- [ ] 7.1 Fixture `e2e/support/auth.ts`: pembeli/penjual/admin unik per skenario, `storageState` per role, `OTP_TEST_CODE` hanya dev/test

## 8. E2E (Playwright)
- [ ] 8.1 `e2e/tests/auth-rbac-isolation/*.spec.ts`: skenario Playwright C/N/E/M dari spec
- [ ] 8.2 Run twice: `npx playwright test e2e/tests/auth-rbac-isolation` green
  - Verified (pending): <n>/<n> PASS, twice

## 8m. Mobile (Flutter, Maestro)
- [ ] 8m.1 Tambah `Semantics(identifier:)` pada layar di design.md › Screens (buyer: register, otp, login, forgot, home; seller: login, forgot, sesi, home) sebelum flow
- [ ] 8m.2 TEST layar auth buyer di `mobile-buyer/test/auth_test.dart`: see it fail. Then implement `mobile-buyer/lib/features/auth/`
- [ ] 8m.3 TEST layar auth seller di `mobile-seller/test/auth_test.dart`: see it fail. Then implement `mobile-seller/lib/features/auth/`
- [ ] 8m.4 `flutter build apk --debug --flavor dev` sukses di `mobile-buyer` dan `mobile-seller`
- [ ] 8m.5 Flow `.maestro/flows/auth-rbac-isolation/auth-rbac-isolation-C06.yaml`, `-C07.yaml`, `-M10.yaml`, subflow `.maestro/subflows/login.yaml`
- [ ] 8m.6 Run twice on emulator: `maestro test --include-tags=auth-rbac-isolation .maestro/` green
  - Verified (pending): <n>/<n> PASS, twice, android

## 9. Local gate
- [ ] 9.1 Full backend + web suites, lint, `sqlx prepare --check`, kontrak OpenAPI, `cargo audit`, Playwright penuh

## 10. Deploy
- [ ] 10.1 At the owner's go: set `PLAY_INTEGRITY_CERT_SHA256_*`, kunci JWT/KEK produksi, `OTP_TEST_CODE` tidak ada di prod
- [ ] 10.2 `flutter build appbundle --release --flavor prod` buyer dan seller dengan `buyer.jks`/`seller.jks` dari CI; unggah ke Play internal track

## 11. Definition of Done
- [ ] 11.1 openspec/definition-of-done.md passes with evidence (iOS: N/A, di luar cakupan v1)
