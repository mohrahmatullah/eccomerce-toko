## Gate 0 decisions

### Actors and role matrix
| Role | Action | Grant/Refuse |
|---|---|---|
| BUYER | `POST /buyer/location/check`, aplikasi menjalankan `gps_gate` | Grant |
| SELLER | `POST /buyer/location/check` | Refuse `403 AUDIENCE_MISMATCH` |
| SELLER | pemeriksaan fix via `GpsGuard` di titik toko, dispatch, deliver, delivery-failed | Grant (fix dan integritas valid) |
| BUYER | `GpsGuard` pada pembuatan order | Grant (fix dan integritas valid) |
| BUYER / SELLER | fix mock, integritas gagal, kecepatan mustahil, akurasi 0 | Refuse `403 MOCK_LOCATION_DETECTED` / `403 INTEGRITY_FAILED` |
| ADMIN | melihat `gps_integrity_events` | Grant (UI di `admin-console`); ubah `mock_gps_policy` hanya SUPER_ADMIN |
| Anonim | semua rute di atas | Refuse `401 UNAUTHENTICATED` |

### Data model
`gps_integrity_events` dan `devices.integrity_level` dari `platform-foundation` (§5.2). Event: `MOCK_FLAG`, `INTEGRITY_FAIL`, `IMPOSSIBLE_SPEED`, `ACCURACY_ANOMALY`, `ADDRESS_MISMATCH` (yang terakhir ditulis oleh checkout). Setting baru [DERIVED]: `gps_risk_challenge_min`=30, `gps_risk_block_min`=70 [VERIFY]; `mock_gps_policy` (`BLOCK`/`WARN`) dan `integrity_mode` (`REAL`/`STUB`) sudah ada. Skor: `MOCK_FLAG`=100, `INTEGRITY_FAIL`=100, `IMPOSSIBLE_SPEED`=100, `ACCURACY_ANOMALY`=100, `ACCURACY_LOW` (>100 m)=40, IP kasar tak konsisten=10 [DERIVED]. Redis: `integ:nonce:{hash}` TTL 180 dtk (FRD §1.5), `gps:last:{user}` TTL 600 dtk [DERIVED] (fix terakhir untuk cek kecepatan; tanpa data pribadi sensitif per aturan §1.5). Kunci registry `cache/keys.rs`.

### API / contract table
| Route | Operation | Permission | Notes |
|---|---|---|---|
| POST `/buyer/location/check` | `GpsFix` + `X-Integrity-Token` → `{ok, reason?}` | `AuthBuyer` | `reason`: `MOCK_WARN`, `ACCURACY_LOW` |
| (extractor) `GpsGuard` | validasi fix + integritas + skor | dipasang oleh change order/checkout/store | |
| POST `/_test/gps-guarded` | rute uji | `AuthBuyer` atau `AuthSeller`; hanya `APP_ENV` dev/test | [DERIVED] untuk C05, M07 |

### Errors
| Status | Code | Message | Rule |
|---|---|---|---|
| 400 | `VALIDATION_ERROR` | Data lokasi tidak valid. | `STALE_FIX`, `FUTURE_FIX`, rentang lat/lng/akurasi |
| 401 | `UNAUTHENTICATED` | Autentikasi diperlukan. | tanpa token |
| 403 | `AUDIENCE_MISMATCH` | Token tidak berlaku untuk aplikasi ini. | token seller di rute buyer |
| 403 | `MOCK_LOCATION_DETECTED` | Matikan aplikasi lokasi palsu. | `MOCK_FLAG`, `IMPOSSIBLE_SPEED`, `ACCURACY_ANOMALY` di `details[].issue` |
| 403 | `INTEGRITY_FAILED` | Verifikasi perangkat gagal. | verdict, replay, token hilang/palsu, cert tak dikenal |

### Events
Publish `gps.mock_threshold_reached` (3 `MOCK_FLAG` / 24 jam; payload `{user_id, device_id, count}`); tulis `gps_integrity_events` per insiden; metrik `gps_events_total{event}`.

### Test data per scenario step
- Fix valid Jakarta: `lat -6.2001, lng 106.8166, accuracy 8.5, is_mock false, provider fused`.
- Fix pasangan lompat (N04, M02): Jakarta lalu Surabaya dalam 60 detik (> 200 km/jam).
- Token uji: STUB menerima `STUB-OK`; skenario gagal memakai `STUB-FAIL-VERDICT`, `STUB-REPLAY` (nonce tetap), `STUB-WRONG-PKG`, `STUB-BAD-CERT`, `STUB-BAD-NONCE` [DERIVED konvensi STUB].
- Akun buyer/seller dari `e2e/support/auth.ts`; 3 insiden mock dengan pembeli yang sama untuk E04.
- Android: emulator API 34, build `dev` buyer dan seller, `FORCE_MOCK_FLAG` via `--dart-define`; GPS off via `scripts/e2e-gps.sh` (`adb shell cmd location set-location-enabled false|true`) [ASSUMPTION].

### Design system
- Design reference (ui-ux-pro-max): (gaya bersih v3: Minimalism & Swiss + Soft UI Evolution, kartu berbayangan tanpa garis, satu aksi oranye per layar) `design-system/daridanke/MASTER.md` + `tokens.css` + mockup `design-system/daridanke/mockups.html`: APK Pembeli layar 1 (GPS gate). Implementasi harus sesuai; selisih dengan mockup adalah FAIL, bukan kosmetik. Token Tailwind/ThemeData diturunkan dari `tokens.css`.
- Styling approach: Flutter `ThemeData` di `lib/core/theme/` (token warna/spacing/typography); komponen bersama `GpsGateScaffold`, `PrimaryButton`, `InfoBanner`. Tailwind tidak dipakai (tanpa web). Reference: tidak ada mock.

### Pages (web)
Tidak ada halaman web.

### Screens (mobile only)
| Platform | Role | Screen | Element ids (Semantics identifier) | States (empty/loading/error) | Hidden / refused | Permissions | Offline behaviour |
|---|---|---|---|---|---|---|---|
| android | BUYER | `gps_gate` | `gps_gate_root`, `gps_gate_enable_button`, `gps_gate_settings_button`, `gps_gate_precise_button`, `gps_gate_accuracy_warning` | GPS mati / izin ditolak / permanen / approximate / akurasi >100 m | semua fitur app; tombol kembali nonaktif | ACCESS_FINE_LOCATION, layanan lokasi | blok tetap tampil; tidak butuh jaringan |
| android | BUYER | `gps_gate_mock_block` | `gps_gate_mock_block`, `gps_gate_mock_help_button` | tampil saat `is_mock` & BLOCK | semua fitur | — | tetap |
| android | BUYER | `gps_gate_unsupported` | `gps_gate_unsupported` | perangkat tanpa penyedia lokasi | semua fitur | — | tetap |
| android | SELLER | `seller_gps_probe` (hanya `dev`) | `seller_gps_probe_run_button`, `seller_gps_probe_result` | idle / verifying / ok / blocked | tidak ada di `prod` | ACCESS_FINE_LOCATION | tombol nonaktif + banner offline |
| android | SELLER | komponen gate pada titik toko/dispatch/deliver/delivery-failed | `gps_gate_root` (komponen sama) | sama dengan buyer | aksi terkunci sampai lolos | ACCESS_FINE_LOCATION | idem |

### Device journey (mobile only)
1. Pembeli membuka APK Pembeli (dev, izin lokasi diberikan, GPS on) dan harus tidak melihat `gps_gate_root`, lalu melihat layar berikutnya.
2. Pembeli menolak izin permanen dan harus melihat `gps_gate_settings_button` dengan "Buka Pengaturan Aplikasi".
3. Pembeli dengan `FORCE_MOCK_FLAG=true` harus melihat `gps_gate_mock_block` "Matikan aplikasi lokasi palsu.".
4. Pembeli mematikan GPS saat aplikasi jalan dan harus melihat `gps_gate_root`; menyalakannya lagi dan gate hilang.
5. Penjual membuka `seller_gps_probe`, menekan `seller_gps_probe_run_button`, dan harus melihat "Lokasi terverifikasi".

### Build & release (mobile only)
| Flavor / scheme | App id | Backend URL | Signing source | Artifact (APK/AAB IPA) | Channel (internal / store / TestFlight) |
|---|---|---|---|---|---|
| `dev` buyer | `com.daridanke.buyer` | `API_BASE_URL` backend throwaway (STUB integrity) | debug keystore | APK `flutter build apk --debug --flavor dev` | emulator Maestro |
| `dev` seller | `com.daridanke.seller` | idem | debug keystore | APK | emulator Maestro |
| `staging`/`prod` | idem | staging/prod URL | `buyer.jks`/`seller.jks` dari CI secrets | AAB | Play internal track (at owner's go); Play Integrity REAL |

### Browser journey
Tidak ada perjalanan browser. Perjalanan API (Playwright `request` fixture): (1) pembeli kirim fix valid, melihat `ok:true`; (2) fix `is_mock=true`, melihat `MOCK_LOCATION_DETECTED`; (3) token integritas gagal, melihat `INTEGRITY_FAILED`; (4) nonce dipakai ulang, melihat `INTEGRITY_FAILED`.

### E2E scenarios
Runner: Playwright `request` fixture (project `api`), Maestro untuk Android (`.maestro/flows/gps-integrity/<id>.yaml`), `cargo test` untuk M06, `flutter test` untuk E05.

| Id | Type | Platform | Role | Page / screen | Steps | Expected | API/DB state | Data |
|---|---|---|---|---|---|---|---|---|
| gps-integrity-C01 | common | android | BUYER | `gps_gate` → beranda | buka app dengan izin dan GPS on | tanpa gate; token uji terkirim | event tidak ada | emulator geo |
| gps-integrity-C02 | common | api | BUYER | `/buyer/location/check` | fix valid + token STUB-OK | `ok:true` | tanpa lokasi permanen | fix Jakarta |
| gps-integrity-C03 | common | android | BUYER | `gps_gate` | GPS off lalu on | gate muncul lalu hilang | — | `scripts/e2e-gps.sh` |
| gps-integrity-C04 | common | api | BUYER | integritas | token valid | diteruskan; nonce TTL 180 | `integ:nonce` ada | STUB-OK |
| gps-integrity-C05 | common | api | SELLER | `/_test/gps-guarded` | fix valid + token | lolos | — | fix Jakarta |
| gps-integrity-C06 | common | api | BUYER | check ×5 | 5 pemeriksaan | tanpa lokasi permanen | hanya Redis TTL ≤600 | fix Jakarta |
| gps-integrity-C07 | common | android | SELLER | `seller_gps_probe` | tekan jalankan | "Lokasi terverifikasi"; `client_signals.emulator=true` | — | emulator geo |
| gps-integrity-C08 | common | api | BUYER | kebijakan WARN | `is_mock=true`, WARN | `ok:true`, `MOCK_WARN` | event MOCK_FLAG | setting uji |
| gps-integrity-N01 | negative | api | BUYER | check | `is_mock=true`, BLOCK | `MOCK_LOCATION_DETECTED` | event MOCK_FLAG | setting BLOCK |
| gps-integrity-N02 | negative | api | BUYER | integritas | verdict gagal | `INTEGRITY_FAILED` | event INTEGRITY_FAIL | STUB-FAIL-VERDICT |
| gps-integrity-N03 | negative | api | BUYER | integritas | nonce dipakai ulang | `INTEGRITY_FAILED` | — | STUB-REPLAY ×2 |
| gps-integrity-N04 | negative | api | BUYER | check | lompat >200 km/jam | `MOCK_LOCATION_DETECTED` IMPOSSIBLE_SPEED | event IMPOSSIBLE_SPEED | Jakarta→Surabaya |
| gps-integrity-N05 | negative | api | BUYER | check | accuracy 0 | `MOCK_LOCATION_DETECTED` ACCURACY_ANOMALY | event | accuracy 0 |
| gps-integrity-N06 | negative | api | BUYER | check | captured_at 121 dtk lalu | `VALIDATION_ERROR` STALE_FIX | tanpa event | fix basi |
| gps-integrity-N07 | negative | android | BUYER | `gps_gate_mock_block` | FORCE_MOCK_FLAG | "Matikan aplikasi lokasi palsu." | tanpa request bisnis | dart-define |
| gps-integrity-N08 | negative | android | BUYER | `gps_gate` | tolak izin permanen | tombol "Buka Pengaturan Aplikasi", teks id-ID | — | izin deny |
| gps-integrity-N09 | negative | api | SELLER | `/buyer/location/check` | token seller | `AUDIENCE_MISMATCH` | tanpa event | akun seller |
| gps-integrity-N10 | negative | api | BUYER | integritas | tanpa `X-Integrity-Token` | `INTEGRITY_FAILED` | tanpa efek | — |
| gps-integrity-E01 | edge | android | BUYER | `gps_gate` | hanya izin approximate | tombol `gps_gate_precise_button` | — | izin approximate |
| gps-integrity-E02 | edge | api | BUYER | check | accuracy 150 | `ok:false` ACCURACY_LOW | tanpa event blokir | accuracy 150 |
| gps-integrity-E03 | edge | api | BUYER | check | captured_at +31 dtk | `VALIDATION_ERROR` FUTURE_FIX; +29 dtk lolos | — | Clock |
| gps-integrity-E04 | edge | api | BUYER | insiden | 3 MOCK_FLAG / 24 jam | event `gps.mock_threshold_reached` sekali | 3 event | buyer uji |
| gps-integrity-E05 | edge | android | BUYER | `gps_gate_unsupported` | tanpa penyedia lokasi | "Perangkat ini tidak mendukung lokasi." | — | fake provider |
| gps-integrity-E06 | edge | android | BUYER | `gps_gate` | GPS off saat berjalan | gate muncul segera | — | `scripts/e2e-gps.sh` |
| gps-integrity-E07 | edge | api | BUYER | check | lat 91 / lng 181 | `VALIDATION_ERROR` | — | koordinat salah |
| gps-integrity-E08 | edge | api | BUYER | Redis mati | check | kecepatan fallback; nonce fail-closed | — | stop redis |
| gps-integrity-M01 | mischief | api | BUYER | check | `is_mock=false` + attestation gagal | `INTEGRITY_FAILED` | event | STUB-FAIL-VERDICT |
| gps-integrity-M02 | mischief | api | BUYER | check | `is_mock=false` + lompat | `MOCK_LOCATION_DETECTED` | event | Jakarta→Surabaya |
| gps-integrity-M03 | mischief | api | BUYER | integritas | nonce dari body lain | `INTEGRITY_FAILED` | — | STUB-BAD-NONCE |
| gps-integrity-M04 | mischief | api | BUYER | integritas | paket ≠ X-App-Id | `INTEGRITY_FAILED` | — | STUB-WRONG-PKG |
| gps-integrity-M05 | mischief | api | BUYER | integritas | cert tidak di allowlist | `INTEGRITY_FAILED` | — | STUB-BAD-CERT |
| gps-integrity-M06 | mischief | api | operator | boot | prod + STUB | proses berhenti | — | env uji |
| gps-integrity-M07 | mischief | api | SELLER | `/_test/gps-guarded` | `is_mock=true` | `MOCK_LOCATION_DETECTED` | tanpa efek | fix mock |
| gps-integrity-M08 | mischief | android | BUYER | `gps_gate` | tombol kembali | gate tetap | — | izin deny |

Rencana berkas: `e2e/tests/gps-integrity/<id>.spec.ts`, `.maestro/flows/gps-integrity/gps-integrity-{C01,C03,C07,N07,N08,E01,E06,M08}.yaml`, `backend/tests/gps_*.rs`, `mobile-buyer/test/gps_gate_test.dart`.

### Open questions
None. (Allowlist sertifikat `PLAY_INTEGRITY_CERT_SHA256_BUYER/SELLER` [VERIFY] A8 dan ambang skor [VERIFY] ditutup sebelum tugas 5 Deploy; tidak menghalangi apply di mode STUB.)
