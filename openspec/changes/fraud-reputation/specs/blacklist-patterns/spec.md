## ADDED Requirements

### Requirement: Penegakan blacklist
Sistem SHALL menolak registrasi, login dan checkout bila hash nomor telepon, perangkat, KTP penjual atau IP ada di `blacklists` (belum `expires_at`) dengan `403` `ACCOUNT_BLACKLISTED` "Akun diblokir.", memakai hash (`value_hash`), bukan nilai mentah.
**FRD**: SEC-22, G9, §5.2 `blacklists`

#### Scenario: Nomor di blacklist
- **WHEN** nomor `+628111222333` ada di `blacklists` kind `PHONE` dan seseorang mendaftar dari perangkat baru
- **THEN** `403` `ACCOUNT_BLACKLISTED` dan tidak ada akun dibuat
- **E2E**: fraud-reputation-N03 (playwright; api)

#### Scenario: Ganti perangkat tidak menghindar
- **WHEN** pemilik nomor terblokir login dengan `X-Device-Id` baru
- **THEN** tetap `403` `ACCOUNT_BLACKLISTED`
- **E2E**: fraud-reputation-M02 (playwright; api)

#### Scenario: Perangkat terblokir
- **WHEN** perangkat dengan fingerprint terblokir membuat akun baru dengan nomor bersih
- **THEN** `403` `ACCOUNT_BLACKLISTED`
- **E2E**: fraud-reputation-M01 (playwright; api)

### Requirement: Cache blokir perangkat
Sistem SHALL menyimpan hasil cek blokir di Redis `dev:blocked:{fp}` (TTL 5 menit), menghapus kunci saat admin menambah atau mencabut blacklist, dan jatuh ke DB bila Redis mati.
**FRD**: §1.5 (`dev:blocked:{fp}`), SEC-22

#### Scenario: Invalidasi saat admin blacklist
- **WHEN** admin memblacklist perangkat yang baru saja dicek dan lolos (cache menyimpan "tidak diblokir")
- **THEN** request berikutnya dari perangkat itu langsung `403` `ACCOUNT_BLACKLISTED` tanpa menunggu TTL
- **E2E**: fraud-reputation-C05 (playwright; api)

#### Scenario: Redis mati
- **WHEN** Redis tidak terjangkau saat perangkat terblokir login
- **THEN** keputusan tetap benar dari DB (`403`)
- **E2E**: fraud-reputation-C05 (playwright; api)

### Requirement: Sumber IP tepercaya
Sistem MUST menentukan IP untuk cek blokir dari proxy tepercaya saja, bukan `X-Forwarded-For` dari klien.
**FRD**: SEC-22 (blacklist IP)

#### Scenario: Header dipalsukan
- **WHEN** IP terblokir mengirim `X-Forwarded-For: 203.0.113.9` palsu
- **THEN** tetap `403` `ACCOUNT_BLACKLISTED`
- **E2E**: fraud-reputation-M05 (playwright; api)

### Requirement: Deteksi pola mencurigakan
Sistem SHALL menandai untuk admin dan menaikkan friksi (menurunkan batas COD/limit order) ketika pola muncul: banyak pembatalan dari satu perangkat/alamat/jaringan, pesanan ke toko sama berulang dibatalkan, banyak akun satu perangkat, jarak pesanan mencurigakan; ambang ditetapkan lewat `system_settings` `[VERIFY]` (nilai ditetapkan owner sebelum apply).
**FRD**: SEC-24

#### Scenario: Banyak pembatalan satu perangkat
- **WHEN** satu perangkat membatalkan pesanan melebihi ambang `pattern_cancel_per_device_24h` dalam 24 jam
- **THEN** satu `fraud_flags` `[DERIVED]` `OPEN` dibuat untuk admin dan batas COD akun-akun itu turun satu tier
- **E2E**: fraud-reputation-E06 (playwright; api)

#### Scenario: Banyak akun satu perangkat
- **WHEN** akun buyer aktif di satu perangkat melebihi `pattern_accounts_per_device`
- **THEN** flag `MULTI_ACCOUNT_DEVICE` dibuat dan tidak ada blokir otomatis
- **E2E**: fraud-reputation-E06 (playwright; api)

### Requirement: Insiden mock GPS menjadi strike
Sistem SHALL, atas laporan `gps-integrity`, membuat flag admin dan strike `MOCK_GPS` bila terjadi 3 insiden mock/integrity dalam 24 jam, dan menyuspend sesuai ambang strike.
**FRD**: SEC-22 (strike mock GPS), SYS-04 (BUY-GPS-02 EC)

#### Scenario: Tiga insiden
- **WHEN** `gps-integrity` melaporkan 3 `MOCK_FLAG` untuk pembeli yang sama dalam 24 jam
- **THEN** satu strike `MOCK_GPS` dan satu flag admin dibuat; dua insiden saja tidak membuat strike
- **E2E**: fraud-reputation-E08 (playwright; api)

### Requirement: Keselamatan fisik dan visibilitas alamat
Sistem SHALL tidak menampilkan alamat rumah pembeli ke penjual sebelum `ACCEPTED` (hanya area kasar dan jarak), menghapus alamat dari tampilan penjual setelah pesanan final + `seller_address_visible_days` (7 hari `[DERIVED]`) dengan akses admin tetap, dan menampilkan pesan keselamatan di app.
**FRD**: SEC-27

#### Scenario: Sebelum dan sesudah masa tampil
- **WHEN** penjual membaca pesanan `PENDING_SELLER`, lalu pesanan `COMPLETED` 8 hari kemudian
- **THEN** pertama hanya area kasar dan jarak; kedua tanpa `address_text`; admin masih melihat alamat penuh
- **E2E**: fraud-reputation-E07 (playwright; api)

#### Scenario: Pesan keselamatan
- **WHEN** pembeli membuka layar rincian COD di APK
- **THEN** teks keselamatan "Bertemu penjual di tempat ramai bila memungkinkan" `[VERIFY]` (redaksi final oleh owner) tampil
- **E2E**: fraud-reputation-C08 (maestro; android)

### Requirement: Otorisasi kontrol anti-fraud
Sistem MUST membatasi penambahan/pencabutan blacklist pada `OPS_ADMIN`, `DISPUTE_MEDIATOR`, `SUPER_ADMIN` dan antrean flag pada admin; `SUPPORT_VIEWER`, penjual dan pembeli `403` `FORBIDDEN_ROLE`; semua perubahan tercatat di `admin_audit_logs` dengan alasan.
**FRD**: SEC-22, SEC-24, §2.2 (Suspend/blacklist pembeli)

#### Scenario: Viewer mencoba blacklist
- **WHEN** `SUPPORT_VIEWER` memanggil `POST /admin/users/{id}/blacklist`
- **THEN** `403` `FORBIDDEN_ROLE` dan `blacklists` tidak berubah
- **E2E**: fraud-reputation-N01 (playwright; api)
