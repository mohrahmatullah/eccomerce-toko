# DoD discovery-radius (2026-12-06)

Verdict: PASS / NEEDS-HUMAN / N/A. Bukti = run langsung kecuali dicatat.

## Gate 0
- PASS: peran, galat, data model, tabel API, data uji ada di `design.md`. `[VERIFY]` indeks tambahan ditutup dengan tes EXPLAIN (`indeks_discovery_ada_dan_dipakai`) dan migrasi `0024_discovery_indexes.sql`.

## Chapter A
- A1 PASS (header manual): tiap requirement punya WHEN/THEN.
- A2 PASS: unit domain (`geo`, `fee`, `eligibility`, geohash) dan 8 tes integrasi di `backend/tests/discovery_api.rs` (digabung, bukan satu berkas per tugas seperti di `tasks.md`).
- A3 PASS: `cargo test -j2 --workspace --no-fail-fast`: 75 biner tes hijau pada DB baru; satu tes seed/skema diperbarui untuk setting `prohibited_keywords` dan `allow_non_id`.
- A4 PASS: `openapi/openapi.json` dibangkitkan ulang (6 rute discovery), `schema.d.ts` mutakhir, `gen_dart_api.py --check` bersih. Model discovery Flutter ditulis tangan (`fromJson`) karena respons berupa `json!` bukan skema; sama seperti klien penjual.
- A5 PASS: Playwright `e2e/tests/discovery-radius` (API 20 skenario + C07 serial pada seed 5.000 toko) hijau dua kali; seluruh suite 248 lulus di tiga run berikutnya. Satu kegagalan sekali di `store-onboarding-kyc` N08 pada satu run penuh tidak dapat direproduksi (12/12 lulus terisolasi, 4 run penuh bersih sesudahnya); penyebab tidak diketahui, NEEDS-HUMAN untuk dipantau di CI.
- A6 PASS: M01 (penjual 403), M04 (401), M02/N01 (404 di luar radius).
- A5m PASS: APK debug `dev` pembeli terbangun; Maestro C01, C02, E01, E07 hijau dua kali di emulator API 35 lewat `scripts/e2e-discovery.sh all` (lokasi dengan `adb emu geo fix`, backend dimulai ulang sebelum tiap run karena batas OTP per-IP 10/jam). Flow memakai regex karena Semantics menggabungkan isi kartu.
- A6m PARTIAL: izin lokasi (diberikan di flow), refresh pindah 250 m (E07, widget test), banner offline sudah ada dari change auth. Mode offline "cache terakhir" tidak dibuat (beranda menampilkan galat bila gagal): NEEDS-HUMAN untuk keputusan (spec design.md menyebut cache terakhir + banner).
- A7a PASS (kode): kartu berbayang tanpa garis, satu warna aksen; selisih terhadap `mockups.html` belum dibandingkan piksel demi piksel (B2).
- A7 PASS: `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `sql_concat_lint`, `lint:routes`, `cargo sqlx prepare --check`, `npm run lint/check` (0 galat), `flutter analyze` bersih (buyer dan seller). Tidak ada skip baru.
- A8 PASS: `docs/discovery.md` baru, `docs/settings.md` diperbarui.

## Anggaran performa (tasks 8.2)
- `bash infra/k6/run-discovery.sh` pada 5.000 toko + 15.000 produk, 20 pembeli, 30 dtk: p95 `discover_stores` = 90,13 ms, `discover_products` = 28,69 ms (batas 300 ms), 840 cek 100% lolos. Hasil: `infra/k6/results/discovery-radius.txt`. API release, Redis aktif.

## Chapter B
- B1 NEEDS-HUMAN: tidak ada keputusan hukum baru.
- B2 NEEDS-HUMAN: pembacaan layar sebagai pembeli nyata; perbandingan dengan mockup.
- B3 NEEDS-HUMAN: review, merge, deploy atas "go" (tasks 9.1).
- B4 NEEDS-HUMAN: AAB rilis bertanda tangan keystore CI (tasks 9.2); perangkat nyata.

## Catatan jujur
- `tasks.md` menyebut migrasi `0050_discovery_indexes.sql`; yang dibuat `0024_discovery_indexes.sql`. Indeks trgm/GiST sudah ada sejak 0004; migrasi baru menambah `products(store_id,status)` dan setting `allow_non_id`.
- Cache `disc:*` hanya menyimpan ID kandidat toko (margin 300 m); filter pencarian tidak termasuk dalam kunci karena hanya himpunan spasial yang di-cache.
- Batas laju memakai GCRA (1 slot pulih per detik): tes N08 memakai lonjakan serentak, bukan permintaan berurutan yang lambat.
- Pencarian typo memakai `word_similarity` (> 0,4) agar kata di tengah nama cocok.
