# Integritas lokasi (gps-integrity)

Rujukan: FRD BUY-GPS-01..03, SEC-10..15, `openspec/changes/gps-integrity/`. Kode galat dan pesan: `backend/crates/api/src/error.rs`.

## 1. Lapisan deteksi

| Lapis | Apa | Di mana | Tes |
|---|---|---|---|
| Klien: gate | izin presisi, layanan lokasi, penyedia ada, akurasi; `GpsGateHost` membungkus seluruh APK Pembeli (cek saat buka, `resume`, dan perubahan layanan; `PopScope` mencegah tombol kembali) | `lib/core/location/gps_gate.dart`, `gps_gate_host.dart`, `location_service.dart` (geolocator) | `gps_gate_test.dart`, `gps_gate_screens_test.dart` |
| Klien: mock | `Location.isMock` / `isFromMockProvider` lewat `MockLocationChannel.kt` (kanal `com.daridanke/mock_location`: `isMock`, `hasProvider`, `signals`); `FORCE_MOCK_FLAG` hanya untuk uji | `mock_detector.dart`, `android/.../MockLocationChannel.kt` | `mock_detector_test.dart` |
| Klien: sinyal | emulator/root/hook sebagai `client_signals`, informatif | `MockDetector.clientSignals` | idem |
| Server: validasi | `lat`/`lng`/`accuracy_m` dalam rentang, `captured_at` maksimal 120 dtk lalu dan 30 dtk depan | `domain/src/geo.rs` | `tests/gps_validate.rs` |
| Server: heuristik | `accuracy_m=0` -> `ACCURACY_ANOMALY`; kecepatan >200 km/jam dan >500 m -> `IMPOSSIBLE_SPEED`; akurasi >100 m -> `CHALLENGE` | `domain/src/gps_risk.rs` | `tests/gps_risk.rs` |
| Server: attestation | verdict Play Integrity: paket = `X-App-Id`, dikenali, sertifikat di allowlist, `MEETS_DEVICE_INTEGRITY`, usia <=120 dtk, nonce sekali pakai | `services/src/integrity.rs` | `tests/gps_api.rs` |
| Server: kebijakan | `mock_gps_policy` BLOCK/WARN; 3 `MOCK_FLAG`/24 jam menerbitkan `gps.mock_threshold_reached` | `services/src/gps.rs` | `tests/gps_api.rs` (E04) |

Skor [DERIVED]: `MOCK_FLAG`, `ACCURACY_ANOMALY`, `IMPOSSIBLE_SPEED` = 100; akurasi rendah = 40. Ambang dari `system_settings`: `gps_risk_challenge_min=30`, `gps_risk_block_min=70` (migrasi `0018`).

Penjual: gate yang sama dipasang per titik kritis (bukan seluruh aplikasi, agar penjual tetap bisa masuk tanpa GPS); layar debug `seller_gps_probe` (hanya `kDebugMode`) memanggil `/_test/gps-guarded`. `IntegrityInterceptor` memasang `X-Integrity-Token` pada permintaan bertanda `extra['integrity']`; debug memakai `STUB-OK`, rilis belum punya penyedia (Play Integrity dihubungkan di 8.2).

## 2. API

`POST /api/v1/buyer/location/check` (`AuthBuyer`), header `X-Integrity-Token`. Body: `lat`, `lng`, `accuracy_m`, `captured_at`, `is_mock`, `provider?`, `client_signals?`. Respons `{ok, reason?}`; `reason`: `MOCK_WARN`, `ACCURACY_LOW`.

| Kasus | Respons |
|---|---|
| fix basi / masa depan / di luar rentang | `400 VALIDATION_ERROR` "Data lokasi tidak valid.", `details[].issue` = `STALE_FIX`, `FUTURE_FIX`, `OUT_OF_RANGE` |
| token penjual | `403 AUDIENCE_MISMATCH` |
| mock (BLOCK), lompat kecepatan, akurasi 0 | `403 MOCK_LOCATION_DETECTED` "Matikan aplikasi lokasi palsu.", `details[].issue` per sinyal |
| token hilang, verdict gagal, replay, paket/sertifikat/nonce salah, Redis mati | `403 INTEGRITY_FAILED` "Verifikasi perangkat gagal." |

Urutan pemeriksaan: autentikasi, validasi fix, integritas, kebijakan mock dan heuristik. Insiden (bukan fix normal) ditulis ke `gps_integrity_events`; fix terakhir hanya di Redis `gps:last:{digest}` (TTL 600 dtk). Fix yang diblokir tidak menjadi pembanding berikutnya.

`GpsGuard` (`routes/location.rs`) adalah extractor untuk titik kritis (order, titik toko, dispatch, deliver, delivery-failed); change berikutnya memasangnya. Rute uji `POST /_test/gps-guarded` hanya aktif bila `ENABLE_TEST_ROUTES=true`.

## 3. Konfigurasi Play Integrity

| Env | Arti |
|---|---|
| `INTEGRITY_MODE` | `STUB` atau `REAL`. Bawaan: `REAL` bila `APP_ENV=prod`, selain itu `STUB`. `STUB` dengan `APP_ENV=prod` menghentikan boot (M06). |
| `PLAY_INTEGRITY_CERT_SHA256_BUYER/SELLER` | allowlist digest sertifikat; diisi saat deploy (tasks 8.1) |

Token uji mode STUB: `STUB-OK` (nonce unik tiap panggilan), `STUB-REPLAY` (nonce tetap), `STUB-FAIL-VERDICT`, `STUB-WRONG-PKG`, `STUB-BAD-CERT`, `STUB-BAD-NONCE`; token lain ditolak.

Catatan: mode `REAL` belum mendekode token ke Google (butuh kredensial layanan, tasks 8.1); sebelum itu `REAL` menolak semua token (fail-closed).

## 4. Batas jujur (SEC-15)

- Flag `is_mock` berasal dari klien; pelaku dengan perangkat ter-root atau hook dapat mengirim `false`. Pertahanan sebenarnya adalah attestation dan heuristik server, bukan flag.
- Heuristik hanya menangkap lompatan kasar dan akurasi mustahil; pelaku yang berpindah wajar dari titik palsu tidak terdeteksi. Pemeriksaan akurasi "seragam persis" dan konsistensi IP kasar belum diimplementasikan (butuh riwayat fix; sinyal tambahan saja).
- Mitigasi residu: batas nilai COD per tier dan sanksi (`fraud-reputation`, `cart-checkout-cod`).
- Cek kecepatan fail-open saat Redis mati; cek nonce fail-closed.
