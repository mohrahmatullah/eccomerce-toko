# DoD catalog-products (2026-12-06)

Verdict: PASS / NEEDS-HUMAN / N/A. Bukti = run langsung kecuali dicatat.

## Gate 0
- PASS: peran, galat, data model, tabel API, data uji ada di `design.md`. `prohibited_keywords` awal kosong (frd-review A6, NEEDS-HUMAN: pemilik mengisi sebelum go-live).

## Chapter A
- A1 PASS (header manual): tiap requirement punya WHEN/THEN di `specs/`.
- A2 PASS: tes backend ditulis di `backend/tests/products_api.rs` (10 tes, digabung; bukan satu berkas per tugas seperti di `tasks.md`) dan `backend/tests/foundation_seed.rs` diperbarui untuk setting baru.
- A3 PASS: `cargo test -j2 --workspace --no-fail-fast`: 75 biner tes hijau pada DB baru (sqlx::test).
- A4 PASS: `openapi/openapi.json` dibangkitkan ulang tanpa diff; klien TS `web/src/lib/api/schema.d.ts` mutakhir. Model Dart: tidak ada skema baru di `MODELS`, klien produk memakai `Map` (lihat catatan).
- A5 PASS: Playwright `e2e/tests/catalog-products` (16 API + 6 web = 22 skenario) hijau dua kali berturut-turut; seluruh suite 211 lulus.
- A6 PASS: M01/M02/M03/M04 (peran, IDOR, SUPPORT_VIEWER tanpa tombol, field asing).
- A5m PASS: APK debug `dev` terbangun; Maestro `catalog-products-C02` hijau dua kali di emulator API 35 (59 dtk dan 58 dtk). Pemilihan foto lewat galeri sistem tidak diotomasi (sama dengan store-onboarding-kyc-C02); alur kirim dengan foto diuji di widget test.
- A6m N/A: izin kamera/galeri memakai dialog sistem `image_picker`; belum diuji di perangkat nyata (B4).
- A7a PASS (kode): token Tailwind dan komponen bersama dipakai; locator Playwright memakai role/label/testid.
- A7 PASS: `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `sql_concat_lint`, `cargo sqlx prepare --check`, `npm run lint`, `npm run check` (0 galat), `flutter analyze` bersih. Tidak ada skip/ignore baru.
- A8 PASS: izin dan kontrak tercermin di OpenAPI; docs modul tidak ada perubahan lain.

## Chapter B
- B1 NEEDS-HUMAN: daftar kata terlarang.
- B2 NEEDS-HUMAN: pembacaan layar sebagai penjual nyata.
- B3 NEEDS-HUMAN: review, merge, deploy atas "go" pemilik (tasks 10.1).
- B4 NEEDS-HUMAN: AAB rilis bertanda tangan dengan keystore CI (tasks 10.2); layar di perangkat nyata.

## Catatan jujur
- `tasks.md` 1.1 menyebut migrasi `0040_catalog_settings.sql`; yang dibuat `0023_catalog_settings.sql` (urutan penomoran repo saat ini).
- Cache pohon `cat:tree` dan invalidasinya ada di `/public/categories` dan `admin_categories.rs`; dites di `products_api.rs` (kategori_c05_c06_n06_n07_m03).
