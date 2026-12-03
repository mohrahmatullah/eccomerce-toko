## 0. Gate 0
- [x] 0.1 Gate 0 decisions complete in design.md (settings DERIVED, daftar 22 pasangan trigger, kode galat)
  - Verified 2026-12-03 on 1eabde2 (+uncommitted design.md): 22 pasangan = FRD §5.2 trigger (dihitung), 34 key settings, katalog §6.1 + `INTERNAL_ERROR`; `openspec validate platform-foundation --strict` valid

## 1. Skema dan migrasi
- [x] 1.1 TEST migrasi bersih dari DB kosong dan idempoten di `backend/tests/foundation_migrations.rs` (C01, E01): see it fail. Then implement `migrations/0001_extensions.sql`, `0002_enums.sql`
  - Verified 2026-12-03 on 3433d04 (+uncommitted 1.1): tes ditulis dulu dan gagal (C01 ekstensi postgis=0, E01 0 migrasi); setelah 0001/0002: 3/3 PASS dua kali (C01, E01, forward-only); fmt + clippy -D warnings bersih
- [x] 1.2 TEST tabel pengguna/auth di `backend/tests/foundation_migrations.rs`: see it fail. Then implement `0003_users_auth.sql`
  - Verified 2026-12-03 on fdcb818 (+uncommitted 1.2): tes ditulis dulu dan gagal (6/9 merah, 42P01 tabel belum ada); setelah 0003: 9/9 PASS dua kali (6 tabel, 8 indeks, CHECK/UNIQUE/CITEXT/cascade/trigger updated_at/enum OTP, geography(Point,4326)); fmt + clippy -D warnings bersih
- [x] 1.3 TEST tabel toko/katalog/media di `backend/tests/foundation_migrations.rs`: see it fail. Then implement `0004_stores_catalog.sql`
  - Verified 2026-12-03 on 0e3ff8b (+uncommitted 1.3): tes ditulis dulu dan gagal (4 merah, 42P01); setelah 0004: 13/13 PASS dua kali (10 tabel, 7 indeks GiST/GIN/parsial, uang BIGINT, CHECK/UNIQUE/cascade/trigger, MultiPolygon geography); fmt + clippy -D warnings bersih. Tabel keranjang ikut di 0004 karena satu blok DDL FRD
- [x] 1.4 TEST tabel order + trigger 22 pasangan di `backend/tests/foundation_order_trigger.rs` (C02, N01): see it fail. Then implement `0005_orders.sql`
  - Verified 2026-12-03 on 1374271 (+uncommitted 1.4): tes ditulis dulu dan gagal (6/6 merah); setelah 0005: 6/6 PASS dua kali, suite workspace 19/19. C02: 22 pasangan sah diterima dan version +1; N01: matriks 13x13 = 22 sah + 13 status sama + 134 ditolak P0001 `INVALID_STATE_TRANSITION`, baris tidak berubah; `order_code_seq` tidak ada (A13); uang BIGINT; fmt + clippy -D warnings bersih
- [x] 1.5 TEST tabel sengketa/refund/anti-fraud di `backend/tests/foundation_migrations.rs`: see it fail. Then implement `0006_disputes_refunds.sql`, `0007_antifraud.sql`
  - Verified 2026-12-03 on cdd3291 (+uncommitted 1.5): tes ditulis dulu dan gagal (4 merah baru, 13 lama hijau); setelah 0006/0007: workspace 23/23 PASS dua kali. 9 tabel, 5 indeks (sengketa terbuka unik per order, antrean, refund terbuka, strike, GPS), nominal BIGINT, CHECK keputusan/REFUND_PARTIAL, FK order-tanpa-cascade menolak DELETE, blacklist/idempotensi unik; fmt + clippy -D warnings bersih
- [x] 1.6 TEST notifikasi/jobs/admin/settings/REVOKE append-only di `backend/tests/foundation_append_only.rs` (M01, M02): see it fail. Then implement `0008_notifications_jobs.sql`, `0009_admin_settings_audit.sql`
  - Verified 2026-12-03 on c59f769 (+uncommitted 1.6): tes ditulis dulu dan gagal (6/6 merah); setelah 0008/0009: 6/6 PASS, workspace 29/29 PASS dua kali. M01: role `daridanke_app` ditolak 42501 untuk UPDATE/DELETE/TRUNCATE pada 3 tabel audit, INSERT tetap boleh; M02: DROP/CREATE/ALTER/TRUNCATE/DISABLE TRIGGER ditolak 42501. Uji mutasi: tanpa baris REVOKE, M01 gagal (OK != 42501). Pembuatan role aman terhadap migrasi paralel; fmt + clippy -D warnings bersih
- [x] 1.7 TEST seed lengkap + 7 kategori di `backend/tests/foundation_seed.rs` (C03): see it fail. Then implement `9000_seed.sql`
  - Verified 2026-12-03 on d1f7671 (+uncommitted 1.7): tes ditulis dulu dan gagal (0 key vs 34); setelah `9000_seed.sql`: C03 PASS, workspace 30/30 PASS dua kali. 34 key (27 FRD §4.0 + 7 DERIVED; koreksi dari klaim awal "35") bernilai default FRD, tiap key berdeskripsi, 7 kategori, 0 user, 0 riwayat. Tes 1.6 disesuaikan: key uji `test_only_key` menggantikan `radius_global_max_m` yang kini disemai
- [x] 1.8 TEST CLI `admin:create` di `backend/tests/foundation_cli.rs` (N02): see it fail. Then implement `crates/cli/src/admin_create.rs`
  - Verified 2026-12-03 on fca7a51 (+uncommitted 1.8): tes ditulis dulu dan gagal (API `cli::admin_create` belum ada); setelah implementasi 4/4 PASS, workspace 34/34 PASS dua kali. N02: pembuatan kedua (juga beda huruf besar/kecil) -> ALREADY_EXISTS, tetap 1 admin; hash argon2id m=65536,t=3,p=1 dengan pepper, password polos tidak tersimpan/tercetak; binary `api admin:create` end-to-end, tanpa PASSWORD_PEPPER berhenti menyebut nama variabel; fmt + clippy -D warnings bersih
- [x] 1.9 TEST `discover_stores` + EXPLAIN GiST di `backend/tests/foundation_geo.rs` (E02, E03): see it fail. Then implement `crates/db/src/geo_queries.rs`
  - Verified 2026-12-03 on 67fffc0 (+uncommitted 1.9): tes ditulis dulu dan gagal (modul `db::geo_queries` belum ada); setelah implementasi 3/3 PASS, workspace 37/37 PASS dua kali. E02: toko di luar radius toko, di luar filter pembeli, di atas global max, dan non-ACTIVE tidak muncul, jarak terurut naik; keyset (distance_m, id) stabil dengan jarak kembar; E03: 5.000 toko, EXPLAIN memuat `stores_loc_gix` tanpa Seq Scan; fmt + clippy -D warnings bersih

## 2. Pengaturan, cache, dan Redis
- [x] 2.1 TEST validasi rentang + riwayat di `backend/tests/foundation_settings.rs` (C04, N03): see it fail. Then implement `crates/db/src/settings.rs`
  - Verified 2026-12-03 on 16ec5b7 (+uncommitted 2.1): 6/6 PASS, workspace 43/43. Catatan jujur: tes dan implementasi ditulis dalam satu langkah sehingga fase merah tidak teramati terpisah; diganti uji mutasi (validate() dimatikan -> 3 tes gagal, dipulihkan -> 6 PASS). C04: radius_global_max_m 10000->8000 tersimpan + 1 riwayat (old/new/changed_by); N03: 30000 -> VALIDATION_ERROR "Nilai di luar rentang yang diizinkan.", nilai dan riwayat tidak berubah; skema = tepat 34 key seed; tipe ketat (float/string untuk uang ditolak); transaksi dibatalkan bila pengubah tidak ada. Keputusan: opsi radius > max disaring saat dibaca, bukan ditolak saat menulis (spec C04); design.md disesuaikan
- [x] 2.2 TEST registry kunci TTL tanpa PII di `backend/tests/foundation_cache_keys.rs` (M04): see it fail. Then implement `crates/cache/src/keys.rs`, `redis.rs`
  - Verified 2026-12-03 on 16ec5b7 (+uncommitted 2.2): tes ditulis dulu dan gagal (modul `cache::keys`/`cache::redis` belum ada); setelah implementasi 7/7 PASS dua kali (Redis nyata di Docker). M04: 18 kunci contoh + NX/GETDEL, semua PTTL > 0, semua terdaftar di KEY_CATALOG, tanpa nomor telepon/NIK di kunci maupun nilai; TTL sesuai tabel FRD §1.5; jitter 54-66 dtk untuk cache dan TTL tepat untuk limiter/lock/idempotensi/nonce; Redis mati -> `CacheError::Unavailable` < 5 dtk. Keputusan [DERIVED]: kunci OTP memakai `Digest` (sha256 32 hex) bukan nomor telepon, karena FRD `otp:cool:{phone}` bertentangan dengan aturan §1.5(1). Detektor PII di tes sempat false-positive pada UUID, diperbaiki + tes detektor
- [x] 2.3 TEST invalidasi `ch:settings` dan fallback DB di `backend/tests/foundation_cache_invalidate.rs` (C09, E07): see it fail. Then implement `crates/cache/src/pubsub.rs`
  - Verified 2026-12-03 on 16ec5b7 (+uncommitted 2.3): tes ditulis dulu dan gagal (modul `cache::pubsub`, `services::settings` belum ada); setelah implementasi 5/5 PASS tiga kali berturut-turut (Redis + Postgres nyata). C09 tingkat layanan: setelah update, cfg:* dihapus, pembaca melihat nilai baru < 1 dtk, `ch:settings` menerima nama key, cache terisi ulang; update ditolak validasi tidak menyentuh cache dan tidak publish; E07 bagian baca: tanpa Redis dan dengan Redis terputus, baca/tulis jatuh ke DB. Catatan: C09 end-to-end Playwright butuh rute admin (milik admin-console), akan dicakup di 3.x lewat CLI/ops bila memungkinkan. Tes Redis diserialkan (Pub/Sub global lintas database)
- [x] 2.4 TEST GCRA limiter semua baris §6.10 di `backend/tests/foundation_rate_limit.rs` (N06, E07): see it fail. Then implement `crates/cache/src/rate_limit.rs` + skrip Lua
  - Verified 2026-12-03 on bc2f0df (+fix): tes ditulis dulu dan gagal (modul `cache::rate_limit` belum ada); setelah implementasi 8/8 PASS. KOREKSI: bukti awal pada commit bc2f0df ("workspace PASS dua kali") keliru; run kedua sebenarnya gagal (`every_policy_allows_exactly_its_limit`, webhook 601 vs 600) dan saya tetap commit karena rantai perintah tidak berhenti di pipeline grep. Akar masalah: tes bergantung jam nyata (GCRA memulihkan 1 slot tiap window/limit; webhook 100 ms). Perbaikan: jam suntikan `check_at` (ARGV[3] pada skrip Lua, TTL panjang pada mode jam palsu) dan semua tes peka-waktu memakainya; jalur jam nyata dites terpisah. Hasil sesudah perbaikan: foundation_rate_limit 25/25 run berturut-turut PASS, workspace penuh 3/3 PASS. Katalog 15 kebijakan = tabel FRD §6.10; N06: 120 lolos, ke-121 -> Limited, Retry-After 1..60; GCRA memulihkan slot tepat pada window/limit (399 ms belum, 400 ms ya); 100 permintaan paralel -> tepat 20 lolos (Lua atomik); kunci rl:* ber-TTL; E07: Redis mati -> OTP/login/PIN fail-closed, discovery tetap melayani dengan limit lokal 60/mnt. Skrip `backend/scripts/check.sh` ditambahkan (fmt+clippy+tes 2x, berhenti pada gagal)
- [ ] 3.1 TEST envelope + `AppError` kode §6.1 di `e2e/tests/platform-foundation/C05.spec.ts`, `N04.spec.ts`, `E04.spec.ts`: see it fail. Then implement `crates/api/src/error.rs`, `crates/dto`
- [ ] 3.2 TEST `426` dan `503` di `e2e/tests/platform-foundation/N05.spec.ts`, `E05.spec.ts`: see it fail. Then implement `middleware/app_version.rs`, `maintenance.rs`, `request_id.rs`
- [ ] 3.3 TEST idempotensi di `e2e/tests/platform-foundation/C10.spec.ts`, `N07.spec.ts`, `E08.spec.ts`: see it fail. Then implement `extractors/idempotency.rs`, `crates/db/src/idempotency.rs`
- [ ] 3.4 TEST validasi/limit body di `e2e/tests/platform-foundation/M05.spec.ts`, `N08.spec.ts`: see it fail. Then implement extractor `ValidatedJson` + layer batas
- [ ] 3.5 TEST header keamanan dan CORS di `e2e/tests/platform-foundation/C11.spec.ts`, `M07.spec.ts`: see it fail. Then implement `app.rs` layers
- [ ] 3.6 TEST endpoint publik di `e2e/tests/platform-foundation/C07.spec.ts`, `E06.spec.ts`: see it fail. Then implement `routes/public.rs`
- [ ] 3.7 TEST endpoint operasional di `e2e/tests/platform-foundation/C08.spec.ts`, `M03.spec.ts`, `M08.spec.ts`, `M10.spec.ts`: see it fail. Then implement `routes/ops.rs`
- [ ] 3.8 TEST kontrak OpenAPI mutakhir di `e2e/tests/platform-foundation/C06.spec.ts`: see it fail. Then implement `utoipa` + `cli openapi`

## 4. Runtime dan job
- [ ] 4.1 TEST runner `SKIP LOCKED`, retry, dead-letter, dedupe di `backend/tests/foundation_jobs.rs` (C12, N09, E09): see it fail. Then implement `crates/worker/src/runner.rs`
- [ ] 4.2 TEST housekeeping dengan `Clock` maju di `backend/tests/foundation_housekeeping.rs` (C13, E10): see it fail. Then implement `crates/worker/src/handlers/housekeeping.rs`
- [ ] 4.3 TEST mode `api|worker|all` dan config tanpa rahasia di `backend/tests/foundation_config.rs` (N10): see it fail. Then implement `main.rs`, `config.rs`

## 5. Infra dan CI
- [ ] 5.1 TEST stack lokal naik di `e2e/tests/platform-foundation/C15.spec.ts`: see it fail. Then implement `infra/docker-compose.yml`, `.env.example`
- [ ] 5.2 TEST lint SQL concat dan kontrak usang di `backend/tests/foundation_ci_lints.rs` (M06, M09): see it fail. Then implement `.github/workflows/backend.yml`, `deny.toml`
- [ ] 5.3 TEST anggaran k6 di `infra/k6/discovery.js` (C14): see it fail. Then implement indeks/seed toko 5.000

## 6. After code
- [ ] 6.1 Dokumen runbook `docs/runbook.md` (WA down, DB failover, rollback setting, cabut sesi), `docs/settings.md`, regenerasi `openapi/openapi.json`

## 7. Test data
- [ ] 7.1 Fixture per skenario: `infra/k6/seed_stores.sql`, helper `e2e/support/api.ts` (request fixture, header klien)

## 8. E2E (Playwright)
- [ ] 8.1 `e2e/tests/platform-foundation/*.spec.ts`: skenario Playwright dari spec (project `api`, `request` fixture)
- [ ] 8.2 Run twice: `npx playwright test e2e/tests/platform-foundation` green
  - Verified (pending): <n>/<n> PASS, twice

## 9. Local gate
- [ ] 9.1 Full backend suite, lint, `sqlx prepare --check`, kontrak OpenAPI, `cargo audit`

## 10. Deploy
- [ ] 10.1 At the owner's go: staging up, migrasi terkontrol, `admin:create` SUPER_ADMIN pertama

## 11. Definition of Done
- [ ] 11.1 openspec/definition-of-done.md passes with evidence (A5m/A6m/A7a = N/A: tanpa UI/mobile)
