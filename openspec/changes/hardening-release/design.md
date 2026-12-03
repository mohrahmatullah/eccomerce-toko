## Gate 0 decisions
### Actors and role matrix
| Role | Action | Grant/Refuse |
|---|---|---|
| CI (mesin) | menjalankan semua skrip pemeriksaan, build AAB dengan secret CI | Grant |
| BUYER / SELLER / ADMIN token | memanggil rute di luar audiensinya | Refuse 403 `AUDIENCE_MISMATCH` / `FORBIDDEN_ROLE` |
| Setiap role × setiap endpoint FRD §6 | matriks sel-per-sel: ✔, ✖ 403, ◐ 404 (objek orang lain) | sumber: FRD §2.2, dihasilkan dari registri rute |
| Pemilik/DevOps | go-live, deploy, Play Console | NEEDS-HUMAN |

### Data model
- Tidak ada tabel baru. Setting `auth_min_iat` [DERIVED] (epoch detik): JWT dengan `iat` lebih kecil ditolak 401 `TOKEN_EXPIRED`; CLI `sessions:revoke-all` mengisinya dan menandai semua `refresh_tokens.revoked_at`.
- Artefak: `e2e/fixtures/frd-routes.json` (daftar rute FRD §6, dibuat dari tabel §6.3–6.9), `e2e/fixtures/rbac-matrix.json` (dari §2.2), `openapi/error_codes.json` (dari `AppError`), seed `infra/seed/stores_5000.sql` [DERIVED].

### API / contract table
| Route | Operation | Permission | Notes |
|---|---|---|---|
| semua rute FRD §6 | diperiksa keberadaan dan izin | per matriks | tidak ada rute baru |
| CLI `cargo run -p cli -- sessions:revoke-all` | cabut sesi massal | operator | [DERIVED] |
| `GET /metrics`, `/healthz`, `/readyz`, `/openapi.json` | diperiksa | internal/publik per FRD §6.9 | |

### Errors
| Status | Code | Message (id-ID) | Rule |
|---|---|---|---|
| 401 | `AUDIENCE_MISMATCH` | Sesi tidak berlaku untuk aplikasi ini. | pasangan `X-App-Id`/`aud` salah (review A17) |
| 401 | `TOKEN_EXPIRED` | Sesi berakhir. Masuk kembali. | `iat` < `auth_min_iat` |
| 403 | `AUDIENCE_MISMATCH` | Sesi tidak berlaku untuk aplikasi ini. | token role/aud tak cocok dengan rute |
| 404 | `NOT_FOUND` | Data tidak ditemukan. | IDOR |
| 409 | `INVALID_STATE_TRANSITION` | Transisi status tidak diizinkan. | di luar tabel T1–T21 |
| 409 | `VERSION_CONFLICT` | Data telah diubah pihak lain. Muat ulang. | accept ganda |
| 422 | `PIN_INVALID` / 423 `PIN_LOCKED` | PIN salah. / Terlalu banyak percobaan. Coba lagi 30 menit. | balapan PIN |

### Events
- Tidak ada event baru. Pipeline CI menerbitkan laporan JUnit, SARIF, dan `reports/` per job.

### Test data per scenario step
Fixture lintas-modul `e2e/fixtures/world.ts`: satu akun per role dan sub-peran, dua pembeli, dua penjual dengan toko ACTIVE, order di tiap status, pesanan dengan PIN aktif; seed 5.000 toko untuk k6; Cargo.lock/manifest uji dengan crate terlarang di `tools/fixtures/bad-deps/`; file rahasia palsu dan `*.jks` palsu dibuat sementara oleh skrip uji (tidak di-commit); AVD API 26 dan AVD terbaru; proxy MITM (mitmproxy) [VERIFY alat].

### Design system
- Design reference (ui-ux-pro-max): (gaya bersih v3: Minimalism & Swiss + Soft UI Evolution, kartu berbayangan tanpa garis, satu aksi oranye per layar) `design-system/daridanke/MASTER.md` + `tokens.css` + mockup `design-system/daridanke/mockups.html`: tidak ada layar khusus; ikuti token dan aturan umum. Implementasi harus sesuai; selisih dengan mockup adalah FAIL, bukan kosmetik. Token Tailwind/ThemeData diturunkan dari `tokens.css`.
- Styling approach: Tailwind CSS (web); tokens file: `web/tailwind.config.ts` (PROPOSED); Flutter `ThemeData`; shared: komponen yang sudah ada; reference: lihat Design reference di atas Change ini tidak menambah UI selain `offline_banner` dan `insecure_connection_notice` di aplikasi.

### Pages (web)
| Role | Menu path | Route | Controls seen | Hidden | Refusal on direct URL | Tokens / components used | Breakpoints checked |
|---|---|---|---|---|---|---|---|
| publik | n/a | `/`, `/seller/login`, `/admin/login` | seluruh halaman diuji axe | n/a | n/a | token kontras `fg`/`surface` | 320, lg |
| SELLER | Dashboard | `/seller/dashboard` | diuji axe | n/a | redirect login | idem | 320, lg |
| ADMIN | Dashboard | `/admin/dashboard` | diuji axe | n/a | 403 bila bukan admin | idem | lg |

### Screens (mobile only)
| Platform | Role | Screen | Element ids (testID / accessibilityId) | States (empty/loading/error) | Hidden / refused | Permissions | Offline behaviour |
|---|---|---|---|---|---|---|---|
| android | BUYER | Beranda (offline) | `offline_banner`, `discovery_list` | daftar cache terakhir | aksi mutasi dinonaktifkan | location | cache terakhir + banner |
| android | BUYER, SELLER | Kegagalan pinning | `insecure_connection_notice` | pesan "Koneksi tidak aman." [DERIVED teks] | semua permintaan ditolak | none | n/a |
| android | BUYER, SELLER | Layar PIN/KYC | tanda `FLAG_SECURE` diperiksa lewat `dumpsys window` | n/a | tangkap layar diblokir | none | n/a |

### Device journey (mobile only)
1. Pembeli membuka APK Pembeli di emulator API 26, harus sampai ke layar utama tanpa crash.
2. Pembeli mematikan jaringan, membuka Beranda, harus melihat `offline_banner` dan daftar terakhir.
3. Perangkat dipaksa lewat proxy MITM, pembeli membuka app, harus melihat `insecure_connection_notice` dan tidak ada data dimuat.

### Build & release (mobile only)
| Flavor / scheme | App id | Backend URL | Signing source | Artifact (APK/AAB) | Channel (internal / store / TestFlight) |
|---|---|---|---|---|---|
| dev | `com.daridanke.buyer` | throwaway | debug keystore | APK debug | CI emulator |
| dev | `com.daridanke.seller` | throwaway | debug keystore | APK debug | CI emulator |
| prod | `com.daridanke.buyer` | prod | CI secret `buyer.jks` | AAB (`--obfuscate --split-debug-info`) | Play internal at owner's go |
| prod | `com.daridanke.seller` | prod | CI secret `seller.jks` (berbeda dari buyer) | AAB | Play internal at owner's go |

### Browser journey
1. Chromium, Firefox, WebKit pada 320 px membuka landing dan login: halaman tampil tanpa scroll horizontal.
2. axe-core pada lima halaman: tidak ada pelanggaran WCAG AA tingkat serius/kritis.

### E2E scenarios
Platform `ci` = skrip pemeriksaan non-user-facing (bukti: log CI), file `scripts/checks/<id>.sh` atau job workflow.

| Id | Type | Platform | Role | Page / screen | Steps | Expected (what the user sees) | API/DB state | Data |
|---|---|---|---|---|---|---|---|---|
| hardening-release-C01 | common | ci | CI | job keamanan | audit, deny, npm audit, pub outdated, SAST, scan rahasia | semua hijau | n/a | pohon bersih |
| hardening-release-C02 | common | ci | CI | job migrasi | `migrate` dua kali di PG16+PostGIS3 kosong, prepare check | sukses | skema sama | DB baru |
| hardening-release-C03 | common | api | CI | `/openapi.json` | validasi + bandingkan `frd-routes.json` | semua rute ada | n/a | n/a |
| hardening-release-C04 | common | api | semua role | semua endpoint | jalankan matriks | status sesuai sel | tidak ada perubahan ilegal | world |
| hardening-release-C05 | common | ci | CI | APK buyer/seller | `apksigner` + `aapt` | applicationId dan sertifikat berbeda | n/a | 2 APK |
| hardening-release-C06 | common | ci | CI | manifest + R8 | analisis APK | `allowBackup=false`, cleartext off, minSdk 26, obfuscated | n/a | 2 APK |
| hardening-release-C07 | common | ci | CI | cold start | `adb shell am start -W` ×5 | median < 3000 ms | n/a | emulator |
| hardening-release-C08 | common | web | publik | landing, login | 3 browser, 320 px | tampil benar | n/a | n/a |
| hardening-release-C09 | common | web | publik/SELLER/ADMIN | 5 halaman | axe-core AA | 0 pelanggaran serius/kritis | n/a | world |
| hardening-release-C10 | common | ci | CI | unit format | Rust/TS/Dart | "Rp 12.500", "02 Des 2026, 17.00 WIB" | n/a | n/a |
| hardening-release-C11 | common | android | BUYER | Beranda | matikan jaringan | `offline_banner` + daftar cache | n/a | buyer |
| hardening-release-C12 | common | ci | CI | pipeline rilis | build 2 AAB dari secret CI | 2 AAB tertanda kunci berbeda | n/a | secret CI |
| hardening-release-C13 | common | ci | CI | go-live | `check-golive.sh` | semua butir otomatis lulus | env/Redis/seed | staging |
| hardening-release-C14 | common | ci | CI | traceability | `check-traceability.sh` | tiap id FRD green/deferred | n/a | traceability |
| hardening-release-C15 | common | api | operator | sesi massal | jalankan CLI | semua token ditolak | refresh tercabut | world |
| hardening-release-C16 | common | ci | CI | inventaris uji | `check-test-inventory.sh` | tiap jenis uji ada | n/a | n/a |
| hardening-release-C17 | common | ci | CI | mapper error | bandingkan `error_codes.json` vs mapper Dart/TS | semua kode terpetakan | n/a | n/a |
| hardening-release-C18 | common | android | BUYER, SELLER | layar utama | buka di AVD API 26 | tampil tanpa crash | n/a | 2 APK |
| hardening-release-C19 | common | ci | CI | tap target | Flutter `androidTapTargetGuideline` | semua ≥ 48 dp | n/a | n/a |
| hardening-release-C20 | common | ci | CI | runbook | `check-runbooks.sh` | 4 runbook ada | n/a | docs |
| hardening-release-C21 | common | ci | CI | FLAG_SECURE | `adb dumpsys window` pada layar PIN/KYC | flag aktif | n/a | emulator |
| hardening-release-N01 | negative | ci | CI | scan rahasia | tanam rahasia palsu | job gagal | n/a | file sementara |
| hardening-release-N02 | negative | ci | CI | cargo deny | manifest uji dengan crate terlarang | job gagal | n/a | bad-deps |
| hardening-release-N03 | negative | api | BUYER/SELLER token | rute silang | buyer→`/seller/*`, seller→`/buyer/*` | 403 `AUDIENCE_MISMATCH` | tidak berubah | world |
| hardening-release-N04 | negative | android | BUYER, SELLER | koneksi | lewat proxy MITM | `insecure_connection_notice` | tidak ada permintaan sukses | proxy |
| hardening-release-N05 | negative | ci | CI | repo | tanam `*.jks` palsu | skrip gagal | n/a | file sementara |
| hardening-release-N06 | negative | ci | CI | mapper | hapus satu entri | uji gagal | n/a | n/a |
| hardening-release-N07 | negative | api | SELLER | deliver | 20 PIN salah paralel | maks 5 terhitung lalu 423 `PIN_LOCKED` | `attempts` ≤ 5 | order PIN |
| hardening-release-N08 | negative | api | semua | transisi | `COMPLETED`→`PENDING_SELLER` | 409 `INVALID_STATE_TRANSITION` | status tetap | order |
| hardening-release-E01 | edge | api | SELLER | accept | 2 permintaan bersamaan | satu 200, satu 409 | stok dikurangi sekali | order |
| hardening-release-E02 | edge | api | BUYER | checkout | 10 permintaan, key sama | satu order, sisanya replay | 1 baris | quote |
| hardening-release-E03 | edge | ci | CI | state machine | semua pasangan status | domain dan trigger DB sepakat | n/a | enum |
| hardening-release-E04 | edge | ci | CI | worker | majukan `Clock` per job | semua tipe job tuntas idempoten | n/a | order |
| hardening-release-E05 | edge | ci | CI | skala | 2 worker + 2 API | tanpa pemrosesan ganda | n/a | jobs |
| hardening-release-E06 | edge | ci | CI | k6 | seed 5.000 toko | p95 sesuai anggaran | n/a | seed |
| hardening-release-E07 | edge | ci | CI | deploy bergulir | biner lama di skema baru | lulus | n/a | 2 versi |
| hardening-release-E08 | edge | api | BUYER | Redis mati | hentikan Redis | discovery tetap jalan; OTP fail-closed | n/a | world |
| hardening-release-E09 | edge | ci | CI | observabilitas | `/metrics` + `promtool` | seri dan aturan alert ada | n/a | n/a |
| hardening-release-E10 | edge | ci | CI | pemulihan | restore backup ke DB kosong | data utuh | n/a | backup uji |
| hardening-release-M01 | mischief | api | ADMIN cookie | `/buyer/*` | panggil | 403 `AUDIENCE_MISMATCH` | tidak berubah | admin |
| hardening-release-M02 | mischief | api | BUYER A | order BUYER B | GET | 404 `NOT_FOUND` | n/a | 2 buyer |
| hardening-release-M03 | mischief | api | SELLER token | `X-App-Id` pembeli dipalsukan | panggil | 401 `AUDIENCE_MISMATCH` | n/a | seller |
| hardening-release-M04 | mischief | api | SELLER refresh | `/auth/buyer/refresh` | rotasi silang | ditolak, family tidak berubah | n/a | seller |
| hardening-release-M05 | mischief | api | BUYER | JWT `aud=buyer`,`role=SELLER` | panggil | 403 `AUDIENCE_MISMATCH` | n/a | token rakitan |

Test file: `e2e/tests/hardening-release/<id>.spec.ts` (web/api), `.maestro/flows/hardening-release/<id>.yaml` (android: C11, C18, N04), `scripts/checks/<id>.sh` (ci).

### Open questions
None.
