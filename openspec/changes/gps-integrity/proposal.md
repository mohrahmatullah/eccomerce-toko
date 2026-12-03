## Why
Radius dua arah dan serah-terima COD hanya adil bila lokasi pembeli dan penjual dapat dipercaya. FRD menilai deteksi fake GPS hanya di klien mudah dibypass (G5); diperlukan lapisan berlapis: gate GPS, deteksi mock di klien, Play Integrity, heuristik server, penegakan ulang di checkout dan serah-terima, dan sanksi.

## What Changes
- Server: validasi `GpsFix`, `POST /buyer/location/check`, kebijakan `mock_gps_policy` (BLOCK/WARN), skor risiko `ALLOW/CHALLENGE/BLOCK`, tabel `gps_integrity_events`, modul `play_integrity` (mode `REAL` dan `STUB`), nonce anti-replay Redis, extractor `GpsGuard`, event `gps.mock_threshold_reached`.
- Flutter (APK Pembeli): `gps_gate` blocking screen, `MockLocationChannel.kt`, `mock_detector`, `play_integrity_service`, layar blokir mock.
- Flutter (APK Penjual): pemakaian gate/mock detector pada titik toko, dispatch, deliver, delivery-failed; layar debug `seller_gps_probe` hanya `dev`.

## Non-goals
- Pembuatan strike `MOCK_GPS` dan suspend otomatis: change `fraud-reputation` (mengonsumsi event di sini).
- Pengecekan jarak alamat antar ↔ GPS (`address_gps_mismatch_m`) dan jarak serah-terima: change `cart-checkout-cod` dan `order-lifecycle-handover`; di sini hanya `GpsGuard`.
- Banding false-positive via dukungan (disebut FRD BUY-GPS-02 EC): diarahkan ke `admin-console`.
- Antivirus, geofencing poligon `service_areas` (change `store-onboarding-kyc`).

## Impact
- Pages per role: tidak ada halaman web.
- Screens per role: Buyer: `gps_gate`, `gps_gate_mock_block`, `gps_gate_unsupported`; Seller: `seller_gps_probe` (dev) dan komponen gate pada alur titik toko/dispatch/deliver.
- APIs / events / data: `POST /buyer/location/check`; header `X-Integrity-Token`; tabel `gps_integrity_events`, `devices.integrity_level`; Redis `integ:nonce:{hash}`, `gps:last:{user}` [DERIVED]; event `gps.mock_threshold_reached`.
- Modules called, events published or consumed: auth extractors (`auth-rbac-isolation`), rate limit dan settings (`platform-foundation`), konsumen event: `fraud-reputation`.
- Builds on (accepted specs, active changes): `platform-foundation`, `auth-rbac-isolation`.
- Platforms: api (Playwright `request`), android (Maestro; dua APK).
- E2E scenarios: 8 C, 10 N, 8 E, 8 M (Playwright api untuk 25; Maestro android untuk 8; `cargo test` M06 dan flutter-test E05)

## Risks
- Play Integrity butuh distribusi Play dan sertifikat rilis: `PLAY_INTEGRITY_CERT_SHA256_BUYER/SELLER` [VERIFY] (A8) dari pemilik; di dev memakai STUB (A2).
- False positive pada perangkat sah: kebijakan WARN tersedia dan event dapat ditinjau admin.
- Emulator tidak punya kondisi GPS mati/tanpa GPS: skenario `needs-adb` memakai skrip pra-langkah `scripts/e2e-gps.sh` dan E05 diuji dengan widget test.
- Ambang skor risiko adalah angka turunan: `gps_risk_challenge_min`=30 dan `gps_risk_block_min`=70 [DERIVED] [VERIFY] dengan pemilik.
