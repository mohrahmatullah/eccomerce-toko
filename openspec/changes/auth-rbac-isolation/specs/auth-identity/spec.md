## ADDED Requirements

### Requirement: Registrasi pembeli dengan OTP WhatsApp
Sistem SHALL mendaftarkan pembeli lewat `POST /auth/buyer/register` setelah OTP WA valid (6 digit, TTL `otp_ttl_sec`=300, maks `otp_max_attempts`=5, cooldown `otp_resend_cooldown_sec`=60), menerima persetujuan ToS/Privasi (versi dan waktu disimpan), dan menerbitkan token `aud=daridanke-buyer`.

**FRD**: BUY-AUTH-01

#### Scenario: Registrasi sukses
- **WHEN** calon pembeli meminta OTP, memasukkan kode benar, nama 2–60 karakter, password 8–72 karakter dan menyetujui ToS
- **THEN** akun `ACTIVE` terbentuk dengan `phone_e164` ternormalisasi (`08…` menjadi `+628…`), `tos_version` dan `tos_accepted_at` terisi, dan token diterbitkan
- **E2E**: auth-rbac-isolation-C01 (playwright; api), auth-rbac-isolation-C06 (maestro; android), auth-rbac-isolation-E06 (playwright; api: format 08… dan +62… dinormalisasi)

#### Scenario: OTP salah
- **WHEN** pembeli memasukkan kode OTP yang salah
- **THEN** ditolak `422 OTP_INVALID` "Kode OTP salah." dengan `attempts_left`, dan tidak ada akun dibuat
- **E2E**: auth-rbac-isolation-N01 (playwright; api)

#### Scenario: OTP terkunci setelah 5 salah
- **WHEN** pembeli salah 5 kali pada OTP yang sama
- **THEN** `423 OTP_LOCKED` "Terlalu banyak percobaan. Minta kode baru." dan OTP tidak bisa dipakai
- **E2E**: auth-rbac-isolation-N02 (playwright; api)

#### Scenario: OTP kedaluwarsa
- **WHEN** kode benar dikirim 301 detik setelah diminta
- **THEN** `422 OTP_INVALID` "Kode OTP kedaluwarsa." dan tidak ada akun dibuat
- **E2E**: auth-rbac-isolation-E01 (playwright; api)

#### Scenario: Nomor di blacklist atau password lemah
- **WHEN** nomor ada di `blacklists` atau password ada di daftar password umum
- **THEN** `403 ACCOUNT_BLACKLISTED` "Akun diblokir." atau `400 VALIDATION_ERROR` pada field `password`, dan tidak ada state berubah
- **E2E**: auth-rbac-isolation-N06 (playwright; api), auth-rbac-isolation-N09 (playwright; api)

### Requirement: Login pembeli, sesi, dan lockout
Sistem SHALL mengautentikasi pembeli lewat `POST /auth/buyer/login` (access 15 mnt, refresh 30 hari terikat `device_id`), mengunci akun 15 menit setelah 5 gagal dalam 15 menit (progresif ×2 maksimal 24 jam), menolak akun `SUSPENDED` dengan alasan dan tanggal berakhir, dan mencabut token family saat logout.

**FRD**: BUY-AUTH-02

#### Scenario: Login sukses
- **WHEN** pembeli aktif login dengan nomor dan password benar dari perangkat yang dikenal
- **THEN** respons 200 berisi `access_token`, `access_expires_in`=900, `refresh_token`, dan `user.role=BUYER`
- **E2E**: auth-rbac-isolation-C02 (playwright; api)

#### Scenario: Lockout progresif
- **WHEN** password salah 5 kali dalam 15 menit
- **THEN** percobaan berikutnya `423 ACCOUNT_LOCKED` "Akun dikunci sementara. Coba lagi 15 menit." walau password benar
- **E2E**: auth-rbac-isolation-N03 (playwright; api)

#### Scenario: Akun disuspend
- **WHEN** akun `SUSPENDED` login
- **THEN** `403 ACCOUNT_SUSPENDED` "Akun ditangguhkan." dengan `status_reason` dan `status_until` di `details`
- **E2E**: auth-rbac-isolation-N05 (playwright; api)

#### Scenario: Token dicabut setelah logout
- **WHEN** pembeli logout lalu memakai access token lama sebelum kedaluwarsa
- **THEN** `401 UNAUTHENTICATED` karena `sess:revoked:{jti}` dan refresh token family dicabut
- **E2E**: auth-rbac-isolation-E08 (playwright; api)

### Requirement: Lupa password, ganti nomor, dan hapus akun pembeli
Sistem SHALL menyediakan reset password via OTP WA, ganti nomor (OTP ke nomor lama dan baru), dan `DELETE /me` yang menganonimkan akun serta menolaknya bila ada order aktif atau sengketa terbuka.

**FRD**: BUY-AUTH-03

#### Scenario: Reset password
- **WHEN** pembeli meminta OTP `RESET_PASSWORD`, memasukkan kode benar dan password baru valid
- **THEN** password berubah, semua sesi dicabut, dan login dengan password lama ditolak
- **E2E**: auth-rbac-isolation-C08 (playwright; api)

#### Scenario: Ganti nomor dengan dua OTP
- **WHEN** pembeli memverifikasi OTP nomor lama lalu OTP nomor baru
- **THEN** `phone_e164` berubah ke nomor baru dan sesi lain dicabut
- **E2E**: auth-rbac-isolation-C13 (playwright; api)

#### Scenario: Hapus akun dengan order aktif
- **WHEN** pembeli yang punya order `PENDING_SELLER` memanggil `DELETE /me`
- **THEN** `409 INVALID_STATE_TRANSITION` "Akun tidak dapat dihapus karena masih ada pesanan aktif atau sengketa." [DERIVED: kode tidak ditetapkan FRD] dan akun tidak berubah
- **E2E**: auth-rbac-isolation-N10 (playwright; api)

#### Scenario: Hapus akun berhasil dianonimkan
- **WHEN** pembeli tanpa order aktif memanggil `DELETE /me`
- **THEN** nama, telepon, dan alamat dianonimkan, `status=DELETED`, data transaksi tetap, dan nomor yang sama dapat mendaftar lagi
- **E2E**: auth-rbac-isolation-E07 (playwright; api)

### Requirement: Registrasi dan login penjual lintas APK dan web
Sistem SHALL mengautentikasi penjual lewat `/auth/seller/*` dengan `role=SELLER` dan `aud` `daridanke-seller` (APK, `X-App-Id=com.daridanke.seller`) atau `daridanke-seller-web` (`X-App-Id=web-seller`), serta menolak akun BUYER dengan `403 ROLE_MISMATCH`.

**FRD**: SEL-AUTH-02

#### Scenario: Login penjual di web dan APK
- **WHEN** penjual login di `/seller/login` atau di APK Penjual dengan kredensial benar
- **THEN** sesi dibuat dan penjual melihat dashboard (APK: layar `seller_home`; web: `/seller/dashboard`)
- **E2E**: auth-rbac-isolation-C04 (playwright; web), auth-rbac-isolation-C07 (maestro; android)

#### Scenario: Akun pembeli login sebagai penjual
- **WHEN** kredensial akun `BUYER` dikirim ke `/auth/seller/login`
- **THEN** `403 ROLE_MISMATCH` "Akun ini bukan akun penjual." dan tidak ada token diterbitkan
- **E2E**: auth-rbac-isolation-N04 (playwright; api)

### Requirement: Sesi aktif dapat dilihat dan dicabut
Sistem SHALL menyediakan `GET /me/sessions` dan `DELETE /me/sessions/{id}` sehingga penjual (dan pembeli) melihat dan mencabut sesi miliknya saja.

**FRD**: SEL-AUTH-03

#### Scenario: Cabut sesi sendiri
- **WHEN** penjual mencabut sesi perangkat lain
- **THEN** refresh token sesi itu tidak berlaku lagi dan sesi tidak muncul di daftar
- **E2E**: auth-rbac-isolation-C09 (playwright; api)

#### Scenario: Cabut sesi milik orang lain
- **WHEN** penjual memanggil `DELETE /me/sessions/{id}` dengan id sesi pengguna lain
- **THEN** `404 NOT_FOUND` "Data tidak ditemukan." dan sesi itu tetap aktif
- **E2E**: auth-rbac-isolation-M01 (playwright; api)

### Requirement: Pemulihan akun penjual
Sistem SHALL menyediakan reset password via OTP WA, ganti nomor WA (OTP ganda), dan ganti password yang mencabut semua sesi lain.

**FRD**: SEL-AUTH-04

#### Scenario: Ganti password mencabut sesi lain
- **WHEN** penjual mengganti password dari satu perangkat
- **THEN** sesi di perangkat lain tidak dapat refresh dan sesi saat ini tetap
- **E2E**: auth-rbac-isolation-C14 (playwright; api)

### Requirement: Login admin dengan TOTP dan sesi cookie
Sistem SHALL mengautentikasi admin lewat `/auth/admin/login` lalu `/auth/admin/mfa/verify` (TOTP wajib), menerbitkan sesi 8 jam dalam cookie `HttpOnly; Secure; SameSite=Strict`, mewajibkan `X-CSRF-Token` pada mutasi, dan mengunci setelah 5 gagal per 15 menit per IP dan akun.

**FRD**: ADM-AUTH-01

#### Scenario: Login admin dua langkah
- **WHEN** admin memasukkan email, password, lalu kode TOTP benar di `/admin/login` dan `/admin/mfa`
- **THEN** admin masuk ke `/admin/dashboard`, cookie sesi `HttpOnly` terpasang, dan tidak ada token di `localStorage`
- **E2E**: auth-rbac-isolation-C05 (playwright; web)

#### Scenario: TOTP salah
- **WHEN** admin memasukkan kode TOTP salah
- **THEN** `401 UNAUTHENTICATED` "Kode verifikasi salah." tampil di halaman dan sesi tidak dibuat
- **E2E**: auth-rbac-isolation-N11 (playwright; web)

#### Scenario: Mutasi tanpa CSRF
- **WHEN** admin yang sudah login mengirim mutasi tanpa `X-CSRF-Token`
- **THEN** `403 CSRF_INVALID` "Token keamanan tidak valid." [DERIVED] dan tidak ada perubahan
- **E2E**: auth-rbac-isolation-M03 (playwright; api)

### Requirement: Grup endpoint autentikasi terpisah dan rotasi refresh
Sistem SHALL menyediakan endpoint §6.3 (OTP request, register, login, refresh, logout, password reset per grup buyer/seller/admin, `GET /me`) dan merotasi refresh token tiap pakai dengan deteksi pemakaian ulang yang mencabut seluruh token family.

**FRD**: §6.3

#### Scenario: Rotasi refresh
- **WHEN** klien memanggil `/auth/buyer/refresh` dengan refresh token valid
- **THEN** diterbitkan pasangan token baru dan refresh lama bertanda `used_at`
- **E2E**: auth-rbac-isolation-C03 (playwright; api)

#### Scenario: Pemakaian ulang refresh token
- **WHEN** refresh token yang sudah dipakai dikirim lagi
- **THEN** `401 TOKEN_REUSE_DETECTED` "Sesi tidak valid. Silakan login ulang." dan seluruh family dicabut
- **E2E**: auth-rbac-isolation-N07 (playwright; api)

#### Scenario: Refresh paralel
- **WHEN** dua permintaan refresh dengan token yang sama tiba bersamaan
- **THEN** tepat satu berhasil dan yang lain `401 TOKEN_REUSE_DETECTED`
- **E2E**: auth-rbac-isolation-E05 (playwright; api)

### Requirement: Kebijakan password argon2id
Sistem SHALL menyimpan password dengan argon2id (m=64 MB, t=3, p=1) ditambah pepper dari environment, minimum 8 karakter, menolak password umum.

**FRD**: SEC-01

#### Scenario: Parameter hash
- **WHEN** password disimpan
- **THEN** `password_hash` berformat argon2id dengan parameter m=65536 KiB, t=3, p=1 dan verifikasi gagal tanpa pepper
- **E2E**: auth-rbac-isolation-C10 (cargo-test; api)

### Requirement: JWT dan refresh token aman
Sistem SHALL menerbitkan access JWT EdDSA 15 menit dengan `kid` (rotasi 90 hari) dan klaim `iss, sub, aud, role, app_pkg, did, jti, iat, exp`, serta refresh token opak 256-bit dengan hash SHA-256 di DB terikat device dan audience (30 hari buyer/seller, 8 jam admin).

**FRD**: SEC-02

#### Scenario: Klaim lengkap
- **WHEN** pembeli login
- **THEN** access token memuat semua klaim di atas dengan `aud=daridanke-buyer`, `app_pkg=com.daridanke.buyer`, `exp - iat = 900`
- **E2E**: auth-rbac-isolation-C11 (playwright; api)

#### Scenario: Token palsu ditolak
- **WHEN** token dengan `alg=none`, tanda tangan salah, atau `kid` tak dikenal dikirim
- **THEN** `401 UNAUTHENTICATED` dan tidak ada data bocor
- **E2E**: auth-rbac-isolation-M09 (playwright; api)

### Requirement: 2FA admin, kode pemulihan, dan re-auth
Sistem SHALL mewajibkan TOTP bagi admin, menerbitkan kode pemulihan sekali pakai, mendukung IP allowlist opsional, dan meminta re-auth untuk aksi sensitif (keputusan sengketa, ubah setting).

**FRD**: SEC-03

#### Scenario: Kode pemulihan sekali pakai
- **WHEN** admin memakai kode pemulihan untuk masuk
- **THEN** masuk berhasil dan kode yang sama ditolak pada percobaan berikutnya
- **E2E**: auth-rbac-isolation-C15 (playwright; api)

#### Scenario: Aksi sensitif tanpa re-auth
- **WHEN** admin mengubah setting tanpa re-auth dalam jendelanya
- **THEN** `401 UNAUTHENTICATED` "Autentikasi ulang diperlukan." dan setting tidak berubah
- **E2E**: auth-rbac-isolation-M05 (playwright; api)

### Requirement: OTP aman dan tanpa enumerasi
Sistem SHALL membuat OTP 6 digit CSPRNG, menyimpan HMAC-SHA256, menerapkan rate limit §6.10 per nomor, IP, dan perangkat, dan memberi respons seragam yang tidak membocorkan keberadaan akun.

**FRD**: SEC-04

#### Scenario: Respons seragam
- **WHEN** OTP diminta untuk nomor terdaftar dan nomor tak terdaftar
- **THEN** kedua respons identik (status, body, waktu dalam toleransi)
- **E2E**: auth-rbac-isolation-E09 (playwright; api)

#### Scenario: Cooldown kirim ulang
- **WHEN** OTP diminta lagi dalam 60 detik
- **THEN** `429 RATE_LIMITED` dengan `Retry-After` dan OTP baru tidak dibuat
- **E2E**: auth-rbac-isolation-E02 (playwright; api)

### Requirement: Login perangkat baru memakai OTP
Sistem SHALL meminta OTP pada login dari perangkat baru, memberi notifikasi login baru, dan mengizinkan pencabutan sesi jarak jauh.

**FRD**: SEC-05

#### Scenario: Perangkat baru
- **WHEN** pembeli login dengan `device_id` yang belum pernah dipakai
- **THEN** respons meminta `otp_code` dan token baru diterbitkan hanya setelah OTP benar
- **E2E**: auth-rbac-isolation-E04 (playwright; api)

### Requirement: Verifikasi nomor sebelum order dan batas akun per perangkat
Sistem SHALL menolak aksi pembuatan order bila nomor belum terverifikasi OTP dan membatasi satu perangkat pada 3 akun pembeli aktif.

**FRD**: SEC-20

#### Scenario: Akun keempat pada satu perangkat
- **WHEN** akun pembeli ke-4 didaftarkan dari perangkat yang sama
- **THEN** `403 DEVICE_ACCOUNT_LIMIT` "Perangkat ini sudah dipakai oleh 3 akun." [DERIVED] dan akun tidak dibuat
- **E2E**: auth-rbac-isolation-N12 (playwright; api)

#### Scenario: Order tanpa verifikasi
- **WHEN** pembeli dengan `phone_verified_at` kosong memanggil guard pembuatan order
- **THEN** `403 PHONE_NOT_VERIFIED` "Verifikasi nomor WhatsApp terlebih dahulu." [DERIVED] dan order tidak dibuat
- **E2E**: auth-rbac-isolation-N13 (playwright; api)

### Requirement: Layar autentikasi di APK dan web
Sistem SHALL menampilkan layar registrasi, OTP, login, dan lupa password di APK Pembeli dan APK Penjual serta halaman login penjual dan admin di web, semua dalam id-ID, dan menampilkan pesan penolakan role di layar.

**FRD**: BUY-AUTH-01, SEL-AUTH-02

#### Scenario: Penolakan role terlihat di layar
- **WHEN** akun penjual login di APK Pembeli
- **THEN** layar menampilkan "Akun ini bukan akun pembeli." dan tetap di layar login
- **E2E**: auth-rbac-isolation-M10 (maestro; android)
