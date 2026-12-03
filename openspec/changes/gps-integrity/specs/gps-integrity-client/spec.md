## ADDED Requirements

### Requirement: Blocking screen izin dan GPS di APK Pembeli
Aplikasi Pembeli SHALL memeriksa izin `ACCESS_FINE_LOCATION` dan layanan lokasi saat dibuka dan pada setiap `resume`, dan bila ditolak atau mati MUST menampilkan layar penuh non-dismissible dengan tombol "Aktifkan Lokasi" tanpa akses fitur lain sampai lolos; saat GPS mati ketika aplikasi berjalan, layar MUST muncul kembali segera.

**FRD**: BUY-GPS-01

#### Scenario: GPS dan izin aktif
- **WHEN** pembeli membuka aplikasi dengan izin presisi dan GPS aktif
- **THEN** layar gate tidak tampil dan aplikasi menuju `buyer_register` atau `home_buyer`
- **E2E**: gps-integrity-C01 (maestro; android)

#### Scenario: GPS dimatikan lalu dinyalakan kembali
- **WHEN** GPS dimatikan saat aplikasi berjalan lalu dinyalakan dan aplikasi kembali ke foreground
- **THEN** `gps_gate` muncul saat GPS mati dan hilang otomatis saat GPS menyala
- **E2E**: gps-integrity-C03 (maestro; android; tag `needs-adb`), gps-integrity-E06 (maestro; android; tag `needs-adb`)

#### Scenario: Izin ditolak permanen
- **WHEN** pembeli menolak izin lokasi dan memilih "Jangan tanya lagi"
- **THEN** layar menampilkan tombol "Buka Pengaturan Aplikasi" (`gps_gate_settings_button`) dan semua fitur tetap terkunci
- **E2E**: gps-integrity-N08 (maestro; android)

#### Scenario: Hanya izin perkiraan
- **WHEN** pembeli hanya memberi izin lokasi "perkiraan"
- **THEN** gate meminta izin "presisi" dengan tombol `gps_gate_precise_button` dan fitur tetap terkunci
- **E2E**: gps-integrity-E01 (maestro; android)

#### Scenario: Perangkat tanpa GPS
- **WHEN** perangkat melaporkan tidak ada penyedia lokasi
- **THEN** layar `gps_gate_unsupported` menampilkan "Perangkat ini tidak mendukung lokasi." dan tidak ada fitur dibuka
- **E2E**: gps-integrity-E05 (flutter-test widget; android; tidak ada emulator tanpa GPS pada Maestro)

#### Scenario: Tombol kembali tidak menutup gate
- **WHEN** pembeli menekan tombol kembali Android pada `gps_gate`
- **THEN** gate tetap tampil dan aplikasi tidak menampilkan layar lain
- **E2E**: gps-integrity-M08 (maestro; android)

### Requirement: Deteksi mock location di klien
Aplikasi SHALL membaca `Location.isMock` (API 31+) atau `isFromMockProvider` (API 18–30) lewat `MockLocationChannel.kt`, menyertakan hasilnya pada `GpsFix.is_mock`, dan menampilkan layar blokir "Matikan aplikasi lokasi palsu." bila `mock_gps_policy=BLOCK` dan flag bernilai true.

**FRD**: SEC-10

#### Scenario: Flag mock membuka layar blokir
- **WHEN** build `dev` dijalankan dengan `FORCE_MOCK_FLAG=true` (override debug) dan lokasi diminta
- **THEN** layar `gps_gate_mock_block` tampil dengan teks "Matikan aplikasi lokasi palsu." dan tidak ada request bisnis dikirim
- **E2E**: gps-integrity-N07 (maestro; android)

### Requirement: Sinyal pendukung klien
Aplikasi SHALL mengumpulkan sinyal tambahan (opsi pengembang "Select mock location app", aplikasi lokasi palsu terpasang, indikasi root/emulator/hook `frida`/`xposed`) dan mengirimkannya sebagai `client_signals` informatif; sinyal ini MUST NOT menjadi satu-satunya dasar blokir.

**FRD**: SEC-11

#### Scenario: Sinyal terkirim tanpa memblokir
- **WHEN** emulator (indikasi emulator) menjalankan build `dev` dengan lokasi valid
- **THEN** `client_signals.emulator=true` terkirim, respons server tetap `ok` pada mode `dev`
- **E2E**: gps-integrity-C07 (maestro; android)

### Requirement: Pemakaian GPS di APK Penjual
Aplikasi Penjual SHALL menjalankan pemeriksaan fix dan integritas yang sama pada penetapan titik toko, `dispatch`, `deliver`, dan `delivery-failed`, dan menolak mock location di titik-titik tersebut.

**FRD**: SEC-14

#### Scenario: Layar uji GPS penjual
- **WHEN** penjual membuka layar debug `seller_gps_probe` pada build `dev` dengan lokasi valid
- **THEN** layar menampilkan "Lokasi terverifikasi" dan `ok=true`
- **E2E**: gps-integrity-C07 (maestro; android)

### Requirement: Klien Play Integrity
Aplikasi SHALL membuat token Play Integrity (standard request) dengan nonce `sha256(user_id‖request_hash‖timestamp)` dan mengirimnya di `X-Integrity-Token`; pada flavor `dev` MUST memakai token uji tetap.

**FRD**: SEC-12

#### Scenario: Token dikirim pada permintaan kritis
- **WHEN** pembeli memicu `/buyer/location/check` dari build `dev`
- **THEN** header `X-Integrity-Token` berisi token uji dan server (mode STUB) menerima
- **E2E**: gps-integrity-C01 (maestro; android)

### Requirement: Teks id-ID dan isolasi dua APK
Aplikasi Pembeli dan Penjual SHALL menampilkan semua teks gate dan blokir dalam id-ID, dan modul `core/location` MUST disalin per aplikasi (bukan dibagi lintas `applicationId`).

**FRD**: BUY-GPS-01

#### Scenario: Teks gate id-ID
- **WHEN** gate tampil karena izin ditolak
- **THEN** tombol dan pesan memakai bahasa Indonesia ("Aktifkan Lokasi")
- **E2E**: gps-integrity-N08 (maestro; android)
