# Anggaran NFR dan cara mengukurnya

| NFR | Anggaran (FRD §7.5) | Pengukuran | Status 2026-12-11 |
|---|---|---|---|
| NFR-01 latensi | p95 discovery <= 300 ms pada 5.000 toko; endpoint lain <= 200 ms; checkout <= 500 ms | k6 `infra/k6/*.js` (`RUN_K6=1 scripts/checks/hardening-release-E06.sh`), seed `infra/k6/seed_stores.sql` | hasil k6 2026-12-06 di `infra/k6/results/` (p95 discovery 28-90 ms); k6 tidak terpasang di host ini sehingga belum diulang |
| NFR-01 cold start | median < 3000 ms (`am start -W` x5) | `scripts/checks/hardening-release-C07.sh` | belum diverifikasi (butuh emulator); skrip SKIP tanpa adb |
| NFR-02 zero-downtime | biner lama jalan di skema baru | `scripts/check-migration-compat.sh` (guard expand/contract, E07) | guard statis lulus; uji biner lama nyata belum (A-catatan di frd-review) |
| NFR-02 uptime 99,5% | bulanan | pemantauan produksi | NEEDS-HUMAN, tidak dapat dibuktikan di CI |
| NFR-03 skala | multi-instance tanpa pemrosesan ganda; pool maks 20 | E05 (`SKIP LOCKED` konkuren) | lulus untuk konkurensi runner; 2 API + 2 worker proses nyata belum |
| NFR-04 backup | RPO <= 15 mnt, RTO <= 2 jam | `scripts/restore-drill.sh` (E10) | drill logika lulus; RPO/RTO nyata = NEEDS-HUMAN |
| NFR-05 observabilitas | `/metrics`, alert | `infra/prometheus/alerts.yml`, E09 (`promtool` via docker) | lulus |
| NFR-06 kompatibilitas | Android 8+ (API 26); Chromium, Firefox, WebKit pada 320 px | C08 Playwright; C18 Maestro | Chromium dan Firefox lulus; WebKit butuh `libavif16`, `libmanette` (sudo) di host ini, jalan di CI `--with-deps`; API 26 belum (AVD hanya API 35) |
| NFR-07 aksesibilitas | WCAG AA serius/kritis nol; target sentuh >= 48 dp | C09 (axe), C19 (`androidTapTargetGuideline`) | lulus |
| NFR-08 lokalisasi | `Rp 12.500`, `02 Des 2026, 17.00 WIB` | C10 (Rust, TS, Dart) | helper baru lulus; pemanggil lama belum dimigrasi (frd-review) |
| NFR-09 offline | banner offline dan daftar cache terakhir | tes widget `offline_cache_test.dart`; Maestro C11 | tes widget lulus; Maestro belum |
| NFR-10 inventaris uji | tiap jenis uji ada | `scripts/check-test-inventory.sh` (C16) | lulus |
| NFR-11 rilis | dua AAB, keystore terpisah, tanpa kunci debug | `.github/workflows/release-android.yml`, C12, C05 | statis lulus; build nyata butuh secret CI |
