# DoD fraud-reputation (2026-12-06)

## Chapter A
- A1 PASS: `openspec validate fraud-reputation --strict` valid.
- A2 PASS: `cargo test --workspace --no-fail-fast` hijau (fraud_rules 8, fraud_db 10, fraud_api 5 + tes lama diperbarui: template WA 10, izin ResetStrikes, job harian 5, pesan COD_BLOCKED).
- A3 PASS: `cargo fmt --check`, clippy `-D warnings`; OpenAPI identik hasil regenerasi; `schema.d.ts` dan model Dart diregenerasi.
- A4 PASS: Playwright `e2e/tests/fraud-reputation` (api 20 + web 2 = 22) hijau dua kali; regresi auth-rbac-isolation, cart-checkout-cod, order-lifecycle api, discovery-radius (133) hijau.
- A5 PASS: web lint/check/vitest (113); Flutter analyze + test buyer (109) dan seller (109).
- A5m PASS: APK debug dev buyer dan seller; Maestro C06, C06-empty, C07, C08 lewat `scripts/e2e-fraud.sh`, hijau dua kali berturut-turut (run pertama gagal karena API belum siap, bukan kode).
- A6 PASS: IDOR/RBAC: parameter pemilik palsu diabaikan, token pembeli 403, reset SUPER only, blacklist viewer 403, admin membuka /seller/strikes ditolak.
- A7 PASS: `docs/fraud.md`, `docs/settings.md` (16 setting), frd-review A56-A61.

## Chapter B
- B1 NEEDS-HUMAN: nilai `[VERIFY]` (rating TRUSTED, ambang pola SEC-24, teks keselamatan) dan A56/A57.
- B2 NEEDS-HUMAN: deploy staging/prod (9.1) dan AAB dengan keystore CI (9.2).

## Catatan jujur
- Tes backend digabung (`fraud_db.rs`, `fraud_api.rs`), bukan satu berkas per tugas; `cargo sqlx prepare --check` tidak relevan (kueri runtime, tanpa `.sqlx`).
- Pola "jarak mencurigakan" belum dibuat; banding akun SUSPENDED tak bisa lewat app (sesi mati).
- Seed Maestro: `e2e/support/seed-fraud.mjs`; restart backend E2E antar run.
