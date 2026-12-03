## Why
Setelah semua fitur ada, sistem hanya siap produksi bila kontrol keamanan lintas-modul, kriteria selesai FRD §7.9, target non-fungsional §7.5, prasyarat go-live dan runbook §7.7 terbukti lewat pemeriksaan otomatis, bukan klaim. Change ini menjadi gerbang rilis: CI keamanan rantai pasok, hardening dua APK, penerimaan lintas-modul (IDOR/RBAC, state machine, konkurensi, beban, isolasi token antar APK), verifikasi NFR terukur, pipeline build bertanda tangan terpisah, dan audit traceability akhir. FRD: SEC-39, SEC-40, §7.9, §7.5, §7.7, §8.5 (bagian tanpa id diberi id DOD-01..DOD-08, NFR-01..NFR-11, GOLIVE-01, RUNBOOK-01, ORDER-85 oleh review ini).

## What Changes
- Pipeline CI: `cargo audit`, `cargo deny`, `npm audit`, `flutter pub outdated`, SAST, scan rahasia; gagal pada temuan tinggi atau rahasia.
- Hardening Flutter di dua APK: obfuscation, SPKI pinning, cleartext off, `allowBackup=false`, `FLAG_SECURE`, R8/ProGuard; skrip pemeriksaan artefak.
- Suite penerimaan lintas-modul: OpenAPI vs rute FRD §6, migrasi bersih, state machine eksaustif (termasuk T21), matriks IDOR/RBAC, balapan (checkout, accept, PIN), worker berjam `Clock`, mapper kode error klien, isolasi token dua APK.
- Verifikasi NFR terukur: performa (k6), skala, observabilitas, kompatibilitas, aksesibilitas, lokalisasi, offline, inventaris pengujian.
- Operasional: pipeline AAB bertanda tangan (keystore terpisah), checklist go-live otomatis, runbook (WA down, DB failover, rollback pengaturan, cabut sesi massal via CLI), audit traceability akhir, urutan implementasi §8.5.

## Non-goals
- Fitur bisnis baru: tidak ada; semua perilaku fungsional milik change lain.
- Uptime 99,5% per bulan dan tinjauan hukum: tidak dapat dibuktikan di CI; `NEEDS-HUMAN`.
- Build iOS: di luar cakupan v1 (FRD §7.8).
- Pengajuan Play Console dan deploy produksi: keputusan pemilik.

## Impact
- Pages per role: tidak ada halaman baru; halaman uji aksesibilitas: `/`, `/seller/login`, `/admin/login`, `/seller/dashboard`, `/admin/dashboard`.
- APIs / events / data: tidak ada API baru; CLI `sessions:revoke-all` [DERIVED] dan setting `auth_min_iat` [DERIVED]; fixture `infra/seed/stores_5000.sql` [DERIVED]; `.github/workflows/*` (nama CI [VERIFY]).
- Modules called: seluruh backend, web, kedua APK.
- Builds on: semua change 1–15 (change ini terakhir).
- Platforms: web, android (Maestro), api (Playwright), ci (skrip; bukti = log CI).
- E2E scenarios: 21 C, 8 N, 10 E, 5 M. Platform `ci` = pemeriksaan non-user-facing yang dijalankan skrip CI; di luar aturan Playwright/Maestro karena tidak ada pengguna yang dilibatkan.

## Risks
- Pemeriksaan butuh emulator, `adb`, `apksigner`, k6, Docker: belum terpasang di host ini; dipasang saat apply.
- Angka beban "10 req/s puncak ×10" (FRD §1.4) ditafsirkan 100 req/s [ASSUMPTION][VERIFY].
- Pemeriksaan Play Integrity nyata tidak mungkin di CI: memakai stub (review A2); verifikasi nyata `NEEDS-HUMAN`.
