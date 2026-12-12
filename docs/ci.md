# CI/CD

Alur cabang: `feature/<change>` ke `develop` (tanpa CI), lalu `develop` ke `main`. CI penuh berjalan pada PR `develop` ke `main`, push ke `main`, dan terjadwal harian.

| Workflow | Isi |
|---|---|
| `.github/workflows/backend.yml` | fmt, clippy `-D warnings`, `sql-concat-lint`, runbook, `cargo test --workspace`, `sqlx prepare --check`, diff OpenAPI, katalog kode galat, migrasi dua kali (C02), guard kompatibilitas migrasi, restore drill, alert Prometheus, go-live (logika), cargo deny/audit, job E2E Playwright (chromium, firefox, webkit), k6 terjadwal |
| `.github/workflows/clients.yml` | web (lint, svelte-check, vitest, build), Flutter x2 (`analyze`, `test`, model Dart dan pemetaan galat mutakhir), cek traceability dan runbook |
| `.github/workflows/security.yml` | pemindai rahasia (`scripts/scan_secrets.py` + gitleaks), cargo deny/audit, `npm audit`, `flutter pub outdated`, Semgrep (SAST, `TODO(verify)`) |
| `.github/workflows/release-android.yml` | manual atau tag `v*`: AAB prod buyer dan seller dengan keystore terpisah dari secret, `--obfuscate --split-debug-info`, `SPKI_PINS`; gagal bila secret kosong; tanpa fallback kunci debug; verifikasi sertifikat berbeda (C05); smoke Maestro (`TODO(verify)`) |
| `.github/workflows/release-seller-apk.yml` | manual (input `tag`) atau tag `seller-v*`: APK prod penjual bertanda tangan `seller.jks` dari secret, `--obfuscate --split-debug-info`, `SPKI_PINS`; gagal bila secret/variabel kosong, tanpa kunci debug; terbit ke GitHub Release sebagai `daridanke-seller.apk` + `.sha256` (jalur distribusi v1, A65); belum pernah dijalankan (butuh secret + GO pemilik) |

## Secret dan variabel untuk rilis

Secret: `ANDROID_{BUYER,SELLER}_{KEYSTORE_B64,STORE_PASSWORD,KEY_PASSWORD,KEY_ALIAS}`, `FIREBASE_{BUYER,SELLER}_GOOGLE_SERVICES_B64`.
Variabel: `API_BASE_URL` (https), `SPKI_PINS` (minimal dua pin: aktif dan cadangan).
Keystore dan `key.properties` tidak pernah di-commit (`scripts/scan_secrets.py` menolak `*.jks`, `key.properties`).

## Skrip lokal

`scripts/checks/hardening-release-<ID>.sh` satu per skenario `ci-script`. Kode keluar 77 berarti SKIP karena prasyarat lingkungan tidak ada; `CI_STRICT=1` menjadikannya gagal. `scripts/check-security.sh` menjalankan seluruh gerbang keamanan lokal.
