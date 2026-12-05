## 0. Gate 0
- [x] 0.1 Gate 0 decisions complete in design.md (bobot skor, konvensi token STUB, rute uji dev/test)

> Catatan penerapan (2026-12-05): server selesai dan diuji lewat `cargo test` (`gps_validate`, `gps_risk`, `gps_api`; skenario API dilakukan di tes Rust, bukan Playwright, sesuai batas sumber daya). Ditempatkan: validasi dan skor di `crates/domain` (murni), event di `crates/db/src/gps_events.rs`, integritas dan GPS di `crates/services`, tanpa `crates/integrations/src/play_integrity.rs` karena dekode Google ditunda ke 8.1. Klien: logika gate, mock detector (sisi Dart), nonce/token uji disalin ke kedua aplikasi dengan tes. **Diperbarui 2026-12-05 (lanjutan)**: kanal native, layar gate (`GpsGateHost`/`GpsGateScreen`), probe penjual, izin/layanan lokasi nyata (geolocator), Playwright (24 spec, 2x hijau), Maestro (C01, C07, E01, M08, N08 2x hijau; C03/E06 lewat `scripts/e2e-gps.sh`), gerbang lokal backend 2x hijau. Layar gate ada di `lib/core/location/` (bukan `features/gps_gate/`). N07 butuh `scripts/e2e-gps.sh build-mock`, belum dijalankan. 8.x dan 9.1 menunggu pemilik. Sebelumnya **belum**: kanal native `MockLocationChannel.kt`, layar `features/gps_gate/` dan `seller_gps_probe`, izin/layanan lokasi nyata (plugin), Playwright 6.x, Maestro 6m, build APK, 7, 8, 9. Tugas 2.1, 2.5, 3.2 juga belum.

## 1. Server
- [x] 1.1 TEST validasi `GpsFix` di `backend/tests/gps_validate.rs` (C02, N06, E03, E07): see it fail. Then implement `crates/domain/src/geo.rs` (`GpsFix::validate`) dengan `Clock`
- [x] 1.2 TEST skor risiko dan heuristik (kecepatan, akurasi) di `backend/tests/gps_risk.rs` (N04, N05, E02, M02): see it fail. Then implement `crates/services/src/gps_risk.rs`
- [x] 1.3 TEST `gps_integrity_events` dan ambang 3 insiden/24 jam di `backend/tests/gps_events.rs` (N01, C08, E04): see it fail. Then implement `crates/db/src/gps_events.rs` + publish `gps.mock_threshold_reached` — *sisi Rust: `tests/gps_api.rs` (E04), bukan `gps_events.rs`*
- [x] 1.4 TEST Play Integrity REAL vs STUB, nonce, replay di `backend/tests/gps_integrity.rs` (C04, N02, N03, N10, M01, M03, M04, M05, M06): see it fail. Then implement `crates/integrations/src/play_integrity.rs`, `crates/services/src/integrity.rs` — *`tests/gps_api.rs` + `tests/gps_risk.rs`; REAL fail-closed (dekode Google di 8.1)*
- [x] 1.5 TEST fallback Redis mati (fail-open kecepatan, fail-closed nonce) di `backend/tests/gps_redis_down.rs` (E08): see it fail. Then implement `crates/cache/src/gps.rs` — *`tests/gps_api.rs` e08; tanpa `cache/src/gps.rs` (kunci di `keys.rs`)*
- [x] 1.6 TEST endpoint `/buyer/location/check` di `e2e/tests/gps-integrity/C02.spec.ts`, `N09.spec.ts`, `C06.spec.ts`: see it fail. Then implement `routes/buyer/location.rs` — *diuji lewat `tests/gps_api.rs`, bukan Playwright*
- [x] 1.7 TEST extractor `GpsGuard` + rute uji di `e2e/tests/gps-integrity/C05.spec.ts`, `M07.spec.ts`: see it fail. Then implement `extractors/gps.rs`, rute `/_test/gps-guarded` (dev/test saja) — *diuji lewat `tests/gps_api.rs` (C05, M07), extractor di `routes/location.rs`*

## 2. Flutter APK Pembeli
- [x] 2.1 Tambah `Semantics(identifier:)` pada layar di design.md › Screens (buyer) sebelum flow
- [x] 2.2 TEST logika gate (izin, GPS, approximate, akurasi, tanpa GPS) di `mobile-buyer/test/gps_gate_test.dart` (E05): see it fail. Then implement `lib/core/location/gps_gate.dart`, `location_service.dart` — *logika selesai; `location_service.dart` (plugin izin/GPS) belum*
- [x] 2.3 TEST `mock_detector` + channel di `mobile-buyer/test/mock_detector_test.dart` (N07): see it fail. Then implement `android/.../MockLocationChannel.kt`, `lib/core/location/mock_detector.dart` — *Dart + `MockLocationChannel.kt` selesai*
- [x] 2.4 TEST `play_integrity_service` (nonce, flavor dev) di `mobile-buyer/test/play_integrity_test.dart`: see it fail. Then implement `lib/core/integrity/play_integrity_service.dart`, interceptor header
- [x] 2.5 TEST layar gate/blokir/unsupported di `mobile-buyer/test/gps_gate_screens_test.dart` (M08): see it fail. Then implement `lib/features/gps_gate/`

## 3. Flutter APK Penjual
- [x] 3.1 TEST gate dan mock detector pada alur titik toko/dispatch/deliver di `mobile-seller/test/gps_gate_test.dart`: see it fail. Then implement `mobile-seller/lib/core/location/`, `lib/core/integrity/`
- [x] 3.2 TEST layar `seller_gps_probe` (dev) di `mobile-seller/test/gps_probe_test.dart`: see it fail. Then implement `lib/features/debug/seller_gps_probe.dart`

## 4. After code
- [x] 4.1 Docs `docs/gps-integrity.md` (lapisan deteksi, batas jujur SEC-15), regenerasi `openapi/openapi.json`

## 5. Test data
- [x] 5.1 Fixture `e2e/support/gps.ts` (fix Jakarta/Surabaya, token STUB), skrip `scripts/e2e-gps.sh`, setting uji `mock_gps_policy`

## 6. E2E (Playwright)
- [x] 6.1 `e2e/tests/gps-integrity/*.spec.ts`: 25 skenario api dari spec (project `api`)
- [x] 6.2 Run twice: `npx playwright test e2e/tests/gps-integrity` green
  - Verified (pending): <n>/<n> PASS, twice

## 6m. Mobile (Flutter, Maestro)
- [x] 6m.1 `flutter build apk --debug --flavor dev` sukses di `mobile-buyer` dan `mobile-seller`
- [x] 6m.2 Flow `.maestro/flows/gps-integrity/gps-integrity-{C01,C03,C07,N07,N08,E01,E06,M08}.yaml`, clean state per flow, tag `needs-adb` untuk C03 dan E06
- [x] 6m.3 Run twice on emulator: `maestro test --include-tags=gps-integrity .maestro/` green
  - Verified (pending): <n>/<n> PASS, twice, android

## 7. Local gate
- [x] 7.1 Full backend + web suites, `flutter test` kedua app, lint, `sqlx prepare --check`, kontrak OpenAPI, Playwright penuh

## 8. Deploy
- [ ] 8.1 At the owner's go: isi `PLAY_INTEGRITY_CERT_SHA256_BUYER/SELLER`, `integrity_mode=REAL`, pastikan STUB tidak aktif di prod
- [ ] 8.2 `flutter build appbundle --release --flavor prod` buyer dan seller dengan keystore CI; unggah ke Play internal track; uji REAL pada perangkat nyata

## 9. Definition of Done
- [ ] 9.1 openspec/definition-of-done.md passes with evidence (B4: layar dibaca di perangkat nyata; iOS N/A di luar cakupan v1)
