# DoD hardening-release (2026-12-11)

Run penuh 2026-12-11 (23d1e02): `cargo test --workspace` 486 lulus 0 gagal; fmt dan clippy `-D warnings` bersih; `sqlx prepare --check`, openapi dan error_codes tanpa selisih; web lint, svelte-check 0 error, vitest 176; Flutter analyze bersih, tes 146 (buyer) dan 131 (seller).

## Gate 0
- PASS: design.md lengkap. Selisih spesifikasi vs perilaku terkirim dicatat A88-A101 di `openspec/frd-review.md`.
- NEEDS-HUMAN: 0.2 (profil beban dan penyedia CI dikonfirmasi pemilik), 0.3 sebagian (k6, mitmproxy, API 26 AVD tidak ada di host ini).

## Chapter A
- A1 PASS: `openspec validate hardening-release --strict` dan `--all --strict` (lihat laporan akhir).
- A2 SEBAGIAN: pemeriksaan keamanan, runbook, go-live, format ditulis bersama implementasi dan lulus pada run pertama (N05, N02, C01 dst.); urutan "lihat gagal dulu" tidak terbukti ketat untuk skrip tersebut. Skrip negatif (planted secret, bad-deps, planned row, repo kosong) membuktikan skrip menolak masukan buruk. Spesifikasi Playwright C04/N03/M05 gagal pada run pertama karena kode galat berbeda dari teks spesifikasi (A88), bukan celah.
- A3 PASS (486 lulus, lihat atas). Catatan: flake `UnexpectedEof` pada setup DB tes (buyer_profile) pernah muncul pada run penuh; dugaan `max_connections` Postgres (A101), 2026-12-11: Postgres dibuat ulang dengan `max_connections=300` (terverifikasi `SHOW`), `cargo test --workspace -j 2` dua kali 486 lulus tanpa `UnexpectedEof` (A101 tetap dipantau).
- A4 PASS: openapi tidak berubah oleh pekerjaan ini kecuali yang tercatat; `gen_dart_api.py --check` rc 0; `gen_error_mappers.py --check`; katalog `openapi/error_codes.json` (54 kode). `flutter analyze` kedua aplikasi bersih.
- A5 PASS: Playwright `hardening-release`: api 13 lulus (dua kali, termasuk world.spec), global 2 (C15, E08) dua kali, web chromium 4 (C08x3 + C09) dua kali, firefox 3 lulus, webkit 3 GAGAL di host ini (butuh `libavif16`/`libmanette-0.2-0` via sudo; A100). Regresi: `cart-checkout-cod` C03 gagal pada run penuh sebelumnya karena asersi `toEqual` terlalu ketat setelah API menambah `eligibility.cod_blocked_until`; itu bug tes, diperbaiki dengan `toMatchObject`, lulus. `platform-foundation/N08` (POST 2 MB) flaky ECONNRESET, tak dapat direproduksi terisolasi (6/6 lulus), diberi retry hanya pada galat soket (A101). Suite penuh 2026-12-12 on 09608b6 (`--workers=1`, project api+api-global+chromium, WebKit/Firefox di luar putaran ini): 425 lulus; kegagalan pertama ditelusuri: 4 karena port stub saya (9101 vs 9100 pada `E2E_STUB_URL`), tes usang N08 (admin dashboard kini ada), C07 (kunci /public/config bertambah) dan catalog-products M03 (A103), semuanya diperbaiki dan lulus ulang; tanpa flake.
- A5m SEBAGIAN (Verified 2026-12-12 on 16bbcbd): APK dev dibangun ulang; Maestro C11 lulus 2x (offline_banner); cold start C07 median buyer 2201/2044 ms, seller 2259/2223 ms (< 3000 ms, emulator API 35 swiftshader, 2 pengukuran); FLAG_SECURE seller C21 terbukti di `dumpsys window` pada wizard KYC (2x, kontrol negatif gagal sesuai harapan). FLAG_SECURE layar PIN pembeli juga terbukti (96ff657). Belum: C18 (butuh AVD API 26, tidak ada di host), N04 (proxy MITM + SPKI_PINS milik pemilik), Maestro `--include-tags=hardening-release` penuh.
- A6 PASS: matriks audiens x seluruh operasi `/buyer`, `/seller`, `/admin` dari OpenAPI (300+ sel) tanpa efek data; IDOR 404 (M02); token rakitan (M05).
- A7 PASS: cargo fmt, clippy -D warnings, web lint, svelte-check, flutter analyze.
- A8 PASS: `docs/ci.md`, `docs/nfr-budgets.md`, `docs/implementation-order.md`, `docs/runbooks/*`.

## Chapter B
- B1 NEEDS-HUMAN: kebijakan, SPKI pin produksi, keputusan A92/A94/A99-A101.
- B3 NEEDS-HUMAN: review, merge, deploy; `check-golive.sh` pada staging nyata.
- B4 NEEDS-HUMAN: AAB rilis dengan `buyer.jks`/`seller.jks` dari secret CI (tidak dicoba di sini), Play Console, perangkat nyata.

## Catatan jujur
- Tidak ada push, merge, deploy, archive.
- Build AAB rilis tidak dicoba (butuh keystore CI); workflow `release-android.yml` hanya divalidasi statis (C12) dan sintaks YAML.
- Semgrep/gitleaks di `security.yml` belum dijalankan.
- E05 (2 API + 2 worker nyata) dan E07 (biner lama pada skema baru) kini dijalankan nyata di host (A95); verifikasi staging tetap NEEDS-HUMAN. E06 masih memakai hasil 2026-12-06 kecuali RUN_K6=1 (A96).
- Task terbuka di tasks.md: 0.x, 2.0 (ikon peluncur), 8m.x, 10.x, 11.1 (alasan di tiap baris).
