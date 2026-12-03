## ADDED Requirements

### Requirement: Aktor dan keunikan akun per role
Sistem SHALL mengenal role `BUYER`, `SELLER`, `ADMIN` (sub-peran `SUPER_ADMIN`, `OPS_ADMIN`, `DISPUTE_MEDIATOR`, `SUPPORT_VIEWER`) dan `SYSTEM`, dengan akun unik per `(phone_e164, role)` sehingga nomor yang sama boleh menjadi pembeli dan penjual terpisah.

**FRD**: §2.1

#### Scenario: Nomor sama untuk dua role
- **WHEN** nomor yang sudah menjadi akun SELLER mendaftar sebagai BUYER dengan OTP valid
- **THEN** akun BUYER terpisah terbentuk dan akun SELLER tidak berubah
- **E2E**: auth-rbac-isolation-E03 (playwright; api)

### Requirement: Matriks akses role
Sistem SHALL menegakkan matriks FRD §2.2 pada setiap pasangan role × endpoint: peran yang tidak diizinkan mendapat `403 FORBIDDEN_ROLE` "Anda tidak memiliki akses." di API dan tidak melihat kontrol terlarang di layar.

**FRD**: §2.2

#### Scenario: Peran yang diizinkan
- **WHEN** pembeli, penjual, dan admin memanggil `GET /me` dengan token role masing-masing
- **THEN** masing-masing menerima profil role-nya sendiri
- **E2E**: auth-rbac-isolation-C12 (playwright; api)

#### Scenario: Seluruh pasangan role × endpoint
- **WHEN** suite menjalankan setiap kombinasi role × rute terproteksi yang terdaftar
- **THEN** hasil sama dengan matriks §2.2 (✔ 2xx, ✖ 403 `FORBIDDEN_ROLE`, ◐ hanya data miliknya)
- **E2E**: auth-rbac-isolation-M08 (playwright; api)

#### Scenario: Peran admin tidak cukup
- **WHEN** `SUPPORT_VIEWER` memanggil `PUT /admin/settings/{key}`
- **THEN** `403 FORBIDDEN_ROLE` dan setting tidak berubah
- **E2E**: auth-rbac-isolation-M05 (playwright; api)

#### Scenario: URL langsung ke halaman terlarang
- **WHEN** sesi penjual membuka `/admin/dashboard`
- **THEN** halaman penolakan "Anda tidak memiliki akses." tampil dan tidak ada data admin dimuat
- **E2E**: auth-rbac-isolation-M07 (playwright; web)

### Requirement: Isolasi autentikasi antar-aplikasi berlapis
Sistem SHALL menegakkan lapis L1–L7: applicationId dan keystore terpisah (L1), endpoint login terpisah (L2), klaim JWT `aud`+`role`+`app_pkg` (L3), header `X-App-Id`/`X-App-Version`/`X-Device-Id` dibandingkan klaim sebagai defense in depth (L4), verifikasi attestation sebagai hook ke change `gps-integrity` (L5), extractor `AuthBuyer`/`AuthSeller`/`AuthAdmin(perm)` (L6), dan filter kepemilikan objek (L7).

**FRD**: §2.3, G6

#### Scenario: Token buyer di endpoint seller
- **WHEN** token `aud=daridanke-buyer` memanggil `/seller/orders`
- **THEN** `403 AUDIENCE_MISMATCH` "Token tidak berlaku untuk aplikasi ini." dan tidak ada data bocor
- **E2E**: auth-rbac-isolation-N08 (playwright; api)

#### Scenario: Header dipalsukan
- **WHEN** token buyer dikirim dengan `X-App-Id: com.daridanke.seller`
- **THEN** `401 UNAUTHENTICATED` karena `app_pkg` tidak cocok dan state tidak berubah
- **E2E**: auth-rbac-isolation-M02 (playwright; api)

#### Scenario: Handler tanpa extractor tidak lolos CI
- **WHEN** sebuah rute di grup `/buyer`, `/seller`, atau `/admin` didaftarkan tanpa extractor autentikasi
- **THEN** lint CI `route-guard-lint` gagal menyebut rute tersebut
- **E2E**: auth-rbac-isolation-M04 (cargo-test; api)

#### Scenario: Pasangan X-App-Id dan audience web seller
- **WHEN** `X-App-Id: web-seller` dipakai bersama token `aud=daridanke-seller-web`, dan `com.daridanke.seller` dengan `aud=daridanke-seller`
- **THEN** keduanya diterima; pasangan lain ditolak `401 AUDIENCE_MISMATCH` (frd-review A17)
- **E2E**: auth-rbac-isolation-C04 (playwright; web)

### Requirement: Perlindungan IDOR pada repository
Sistem SHALL menyertakan `buyer_id = $auth` atau `store_id = $auth_store` pada setiap query objek, dan objek milik orang lain MUST mengembalikan `404 NOT_FOUND` "Data tidak ditemukan." tanpa membedakan dari objek yang tidak ada.

**FRD**: SEC-32

#### Scenario: Akses objek orang lain
- **WHEN** pembeli A membaca atau mengubah alamat atau pesanan milik pembeli B dengan id valid
- **THEN** `404 NOT_FOUND` identik dengan id yang tidak ada dan data B tidak berubah
- **E2E**: auth-rbac-isolation-M01 (playwright; api)

### Requirement: Primitif enkripsi kolom sensitif
Sistem SHALL menyediakan enkripsi AES-256-GCM dengan KEK dari KMS atau environment, versi kunci, dan rotasi, dipakai untuk NIK, PIN, dan secret TOTP.

**FRD**: SEC-37

#### Scenario: Enkripsi dan rotasi
- **WHEN** nilai dienkripsi dengan kunci v1, kunci dirotasi ke v2, lalu nilai lama didekripsi
- **THEN** nilai kembali utuh dan enkripsi baru memakai v2; ciphertext yang dirusak ditolak
- **E2E**: auth-rbac-isolation-E10 (cargo-test; api)

### Requirement: Log bebas data sensitif
Sistem SHALL memastikan log dan audit tidak memuat password, OTP, PIN, token, atau NIK.

**FRD**: SEC-41

#### Scenario: Pemindaian log
- **WHEN** alur registrasi, login, dan reset password dijalankan lalu log keluaran dipindai
- **THEN** tidak ada kecocokan terhadap password, kode OTP, token, atau NIK uji
- **E2E**: auth-rbac-isolation-M06 (cargo-test; api)

### Requirement: Teks dan penolakan id-ID
Sistem SHALL menampilkan semua pesan penolakan autentikasi dan otorisasi dalam id-ID tanpa mengubah state.

**FRD**: §6.1, §2.2

#### Scenario: Pesan id-ID di layar
- **WHEN** pengguna mengirim kredensial salah di halaman login web
- **THEN** pesan galat berbahasa Indonesia tampil dan tidak ada sesi dibuat
- **E2E**: auth-rbac-isolation-N11 (playwright; web)
