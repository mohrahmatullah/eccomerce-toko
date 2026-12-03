## ADDED Requirements

### Requirement: Validasi GpsFix
Sistem SHALL memvalidasi setiap `GpsFix` (`lat` ∈ [-90,90], `lng` ∈ [-180,180], `accuracy_m` ∈ [0,5000], `captured_at` tidak lebih tua dari 2 menit dan tidak lebih dari 30 detik di masa depan) dan menolak yang tidak valid dengan `400 VALIDATION_ERROR` tanpa mengubah state.

**FRD**: BUY-GPS-02

#### Scenario: Fix valid diterima
- **WHEN** klien mengirim `GpsFix` dengan `captured_at` 10 detik lalu dan `accuracy_m=8.5`
- **THEN** validasi lolos dan fix diteruskan ke penilaian risiko
- **E2E**: gps-integrity-C02 (playwright; api)

#### Scenario: Fix basi atau di masa depan
- **WHEN** `captured_at` berumur 121 detik, atau 31 detik di masa depan
- **THEN** `400 VALIDATION_ERROR` "Data lokasi tidak valid." dengan `details[].issue` `STALE_FIX` atau `FUTURE_FIX`, dan tidak ada event dibuat selain log validasi
- **E2E**: gps-integrity-N06 (playwright; api), gps-integrity-E03 (playwright; api)

#### Scenario: Koordinat di luar rentang
- **WHEN** `lat=91` atau `lng=181`
- **THEN** `400 VALIDATION_ERROR` pada field terkait dan tidak ada state berubah
- **E2E**: gps-integrity-E07 (playwright; api)

### Requirement: Endpoint pemeriksaan lokasi pembeli
Sistem SHALL menyediakan `POST /buyer/location/check` (extractor `AuthBuyer`, `aud=daridanke-buyer`) yang menerima `GpsFix` dan `X-Integrity-Token`, lalu mengembalikan `{ok, reason?}`, serta menolak token role lain.

**FRD**: BUY-GPS-03

#### Scenario: Pembeli dengan lokasi asli
- **WHEN** pembeli mengirim fix valid dengan `is_mock=false` dan token integritas valid
- **THEN** respons 200 `{ "ok": true }` dan tidak ada koordinat disimpan permanen
- **E2E**: gps-integrity-C02 (playwright; api)

#### Scenario: Token penjual dipakai
- **WHEN** token `aud=daridanke-seller` memanggil `/buyer/location/check`
- **THEN** `403 AUDIENCE_MISMATCH` "Token tidak berlaku untuk aplikasi ini." dan tidak ada event dibuat
- **E2E**: gps-integrity-N09 (playwright; api)

### Requirement: Kebijakan mock location di server
Sistem SHALL menolak fix ber-`is_mock=true` dengan `403 MOCK_LOCATION_DETECTED` "Matikan aplikasi lokasi palsu." dan mencatat `gps_integrity_events` bila `mock_gps_policy=BLOCK`, serta hanya mencatat bila `mock_gps_policy=WARN`.

**FRD**: BUY-GPS-02

#### Scenario: Kebijakan BLOCK
- **WHEN** `mock_gps_policy=BLOCK` dan pembeli mengirim fix `is_mock=true`
- **THEN** `403 MOCK_LOCATION_DETECTED` dan satu baris `gps_integrity_events` dengan `event=MOCK_FLAG`
- **E2E**: gps-integrity-N01 (playwright; api)

#### Scenario: Kebijakan WARN
- **WHEN** `mock_gps_policy=WARN` dan fix `is_mock=true`
- **THEN** respons 200 `{ "ok": true, "reason": "MOCK_WARN" }` dan event `MOCK_FLAG` tetap tercatat
- **E2E**: gps-integrity-C08 (playwright; api)

### Requirement: Ambang insiden mock berulang
Sistem SHALL menandai akun untuk admin dan memublikasikan event `gps.mock_threshold_reached` bila terjadi 3 insiden mock dalam 24 jam; pembuatan strike `MOCK_GPS` dan suspend dilakukan change `fraud-reputation` yang mengonsumsi event ini.

**FRD**: BUY-GPS-02

#### Scenario: Tiga insiden dalam 24 jam
- **WHEN** satu pembeli menghasilkan 3 event `MOCK_FLAG` dalam 24 jam
- **THEN** event `gps.mock_threshold_reached` dipublikasikan sekali dan `users` ditandai `flagged_for_review` pada metadata event
- **E2E**: gps-integrity-E04 (playwright; api)

### Requirement: Verifikasi Play Integrity (standard request)
Sistem SHALL memverifikasi token Play Integrity pada endpoint kritis dan menolak yang gagal dengan `403 INTEGRITY_FAILED` "Verifikasi perangkat gagal."; pemeriksaan: paket = `X-App-Id`, `PLAY_RECOGNIZED`, digest sertifikat resmi, `MEETS_DEVICE_INTEGRITY`, usia ≤ 2 menit, nonce `sha256(user_id‖request_hash‖timestamp)` sekali pakai (`SET integ:nonce:{hash} 1 NX EX 180`). `integrity_mode=STUB` hanya untuk `dev`/`test`; `prod` MUST `REAL`.

**FRD**: SEC-12

#### Scenario: Token integritas valid
- **WHEN** klien Android resmi mengirim token yang lolos semua pemeriksaan
- **THEN** permintaan diteruskan dan nonce tercatat di Redis dengan TTL 180 detik
- **E2E**: gps-integrity-C04 (playwright; api) [mode STUB di test]

#### Scenario: Verdict gagal atau nonce dipakai ulang
- **WHEN** verdict bukan `PLAY_RECOGNIZED`, atau nonce yang sama dikirim dua kali
- **THEN** `403 INTEGRITY_FAILED` dan event `INTEGRITY_FAIL` tercatat; tidak ada state bisnis berubah
- **E2E**: gps-integrity-N02 (playwright; api), gps-integrity-N03 (playwright; api)

#### Scenario: Token hilang pada endpoint wajib
- **WHEN** `X-Integrity-Token` tidak dikirim ke endpoint yang mewajibkannya
- **THEN** `403 INTEGRITY_FAILED` dan tidak ada state berubah
- **E2E**: gps-integrity-N10 (playwright; api)

#### Scenario: Token dipalsukan atau dari aplikasi lain
- **WHEN** nonce berasal dari body berbeda, paket tidak cocok `X-App-Id`, atau digest sertifikat tidak ada di allowlist
- **THEN** `403 INTEGRITY_FAILED` pada ketiga kasus
- **E2E**: gps-integrity-M03 (playwright; api), gps-integrity-M04 (playwright; api), gps-integrity-M05 (playwright; api)

#### Scenario: STUB dilarang di produksi
- **WHEN** API dijalankan dengan `APP_ENV=prod` dan `integrity_mode=STUB`
- **THEN** proses berhenti dengan galat konfigurasi dan tidak melayani permintaan
- **E2E**: gps-integrity-M06 (cargo-test; api)

### Requirement: Heuristik server dan skor risiko
Sistem SHALL menghitung skor risiko dari fix (akurasi `accuracy_m` 1–100 wajar, kecepatan antar-fix > 200 km/jam → `IMPOSSIBLE_SPEED`, `accuracy_m=0` atau seragam persis → `ACCURACY_ANOMALY`, konsistensi IP kasar sebagai sinyal tambahan saja), menghasilkan keputusan `ALLOW`, `CHALLENGE` (minta ulang/foto), atau `BLOCK`, dan menulis `gps_integrity_events`.

**FRD**: SEC-13, §7.2

#### Scenario: Kecepatan mustahil
- **WHEN** dua fix berturut-turut menunjukkan perpindahan setara > 200 km/jam
- **THEN** `403 MOCK_LOCATION_DETECTED` dengan `details[].issue=IMPOSSIBLE_SPEED` dan event `IMPOSSIBLE_SPEED`
- **E2E**: gps-integrity-N04 (playwright; api)

#### Scenario: Akurasi mencurigakan
- **WHEN** `accuracy_m=0`
- **THEN** `403 MOCK_LOCATION_DETECTED` dengan `details[].issue=ACCURACY_ANOMALY`
- **E2E**: gps-integrity-N05 (playwright; api)

#### Scenario: Akurasi rendah memicu CHALLENGE
- **WHEN** `accuracy_m=150`
- **THEN** respons 200 `{ "ok": false, "reason": "ACCURACY_LOW" }` (klien menunggu fix lebih baik) dan tidak ada event blokir
- **E2E**: gps-integrity-E02 (playwright; api)

#### Scenario: Redis mati
- **WHEN** Redis tidak terjangkau
- **THEN** cek kecepatan memakai fallback lokal/DB tanpa menolak pengguna sah, sedangkan cek nonce integritas fail-closed `403 INTEGRITY_FAILED`
- **E2E**: gps-integrity-E08 (playwright; api)

### Requirement: Penegakan ulang di titik kritis
Sistem SHALL menyediakan extractor `GpsGuard` yang dipasang pada pembuatan order, `/seller/orders/{id}/dispatch`, `/deliver`, `/delivery-failed`, dan penetapan titik toko, sehingga pembeli maupun penjual wajib lolos pemeriksaan fix dan integritas pada setiap titik, bukan hanya saat browsing.

**FRD**: SEC-14

#### Scenario: Penjual dengan fix asli
- **WHEN** penjual memanggil rute uji `GpsGuard` dengan fix valid dan token integritas valid
- **THEN** permintaan lolos
- **E2E**: gps-integrity-C05 (playwright; api) [rute uji dev/test `[DERIVED]`]

#### Scenario: Penjual dengan mock location
- **WHEN** penjual memanggil rute `GpsGuard` dengan `is_mock=true`
- **THEN** `403 MOCK_LOCATION_DETECTED` dan tidak ada state berubah
- **E2E**: gps-integrity-M07 (playwright; api)

### Requirement: Keputusan akhir berbasis attestation dan heuristik server
Sistem SHALL tidak mempercayai flag klien `is_mock=false` sebagai satu-satunya dasar: attestation dan heuristik server MUST dapat memblokir walau klien melaporkan lokasi asli; pembatasan nilai COD per tier dan sanksi adalah mitigasi residu.

**FRD**: SEC-15, G5

#### Scenario: Klien berbohong, attestation gagal
- **WHEN** fix `is_mock=false` dikirim bersama token integritas yang gagal
- **THEN** `403 INTEGRITY_FAILED` walau flag klien bersih
- **E2E**: gps-integrity-M01 (playwright; api)

#### Scenario: Klien berbohong, heuristik gagal
- **WHEN** fix `is_mock=false` dengan lompatan kecepatan > 200 km/jam dan token valid
- **THEN** `403 MOCK_LOCATION_DETECTED` `IMPOSSIBLE_SPEED`
- **E2E**: gps-integrity-M02 (playwright; api)

### Requirement: Lokasi tidak disimpan permanen dan teks id-ID
Sistem SHALL menerima posisi sebagai parameter permintaan (bukan stream), tidak menyimpan koordinat pembeli kecuali pada `orders`, alamat tersimpan, dan baris `gps_integrity_events` insiden, dan semua pesan penolakan MUST id-ID.

**FRD**: BUY-GPS-03

#### Scenario: Discovery tidak menyimpan lokasi
- **WHEN** pembeli memeriksa lokasi 5 kali lewat `/buyer/location/check`
- **THEN** tidak ada baris lokasi baru di tabel mana pun selain `gps_integrity_events` insiden, dan Redis hanya menyimpan fix terakhir dengan TTL ≤ 10 menit [DERIVED]
- **E2E**: gps-integrity-C06 (playwright; api)
