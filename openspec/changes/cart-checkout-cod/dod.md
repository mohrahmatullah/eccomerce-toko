# DoD cart-checkout-cod (2026-12-06)

Verdict: PASS / NEEDS-HUMAN / N/A. Bukti = run langsung kecuali dicatat.

## Gate 0
- PASS: peran, galat, data model, tabel API, data uji ada di `design.md`. `[VERIFY]` batas COD tier `REGULAR` ditetapkan: setting `cod_max_amount_regular` = 500.000 `[DERIVED]` (migrasi `0025_checkout.sql`, `domain::settings_schema`, `docs/settings.md`); tambahan `order_max_lines` = 30 `[DERIVED]`.

## Chapter A
- A1 PASS (header manual): tiap requirement punya WHEN/THEN.
- A2 PASS: unit domain `pricing`, `order_code`, `cod_limit` (12 tes) dan 10 tes integrasi di `backend/tests/checkout_api.rs` (digabung, bukan satu berkas per tugas seperti di `tasks.md`): keranjang, alamat, quote, order, idempotensi, serentak, guard T1, batas, efek samping, IDOR/RBAC, skema.
- A3 PASS: `cargo test --workspace --no-fail-fast` hijau pada DB baru; dua tes lama diperbarui (jumlah katalog galat 45 -> 48; kontrak OpenAPI dibangkitkan ulang).
- A4 PASS: `openapi/openapi.json` (9 rute baru), `schema.d.ts`, `gen_dart_api.py --check` bersih. Model keranjang/checkout Flutter ditulis tangan (respons `json!`), seperti discovery.
- A5 PASS: Playwright `e2e/tests/cart-checkout-cod` (API: C03-C10, N01-N15, E01-E08, M01-M07 + N06 serial di `global.spec.ts`) hijau; seluruh suite API 263 lulus.
- A6 PASS: M01/N15 (penjual 403), M07 (alamat orang lain 404), M02/M03 (field tak dikenal 400), M04 (quote sekali pakai), M06 (mock GPS 403).
- A5m: APK debug `dev` pembeli terbangun; Maestro C01 dan C02 lewat `scripts/e2e-checkout.sh all` (lokasi dengan `adb emu geo fix`).
- A6m PARTIAL: tombol Batalkan di layar status sengaja nonaktif (pembatalan T4 milik `order-lifecycle-handover`); pin peta berupa konfirmasi kotak centang (peta interaktif belum ada); keranjang offline "cache + banner" tidak dibuat (galat jaringan ditampilkan): NEEDS-HUMAN.
- A7a PASS (kode): kartu berbayang tanpa garis, satu aksi aksen per layar; selisih terhadap `mockups.html` layar 3 belum dibandingkan piksel demi piksel (B2).
- A7 PASS: `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `sql_concat_lint`, `cargo sqlx prepare --check`, `flutter analyze` bersih (buyer dan seller), 92 tes buyer lulus. Tidak ada skip baru.
- A8 PASS: `docs/checkout.md` baru, `docs/settings.md` diperbarui.

## Anggaran performa (tasks 9.2)
- `bash infra/k6/run-checkout.sh` (30 pembeli x 3 order, API release, Redis aktif): p95 order = 62 ms, quote = 74 ms, keranjang = 45 ms (batas 500 ms), 270 cek 100% lolos. Hasil: `infra/k6/results/checkout.txt`.

## Chapter B
- B1 NEEDS-HUMAN: tidak ada keputusan hukum baru.
- B2 NEEDS-HUMAN: pembacaan layar sebagai pembeli nyata; perbandingan dengan mockup.
- B3 NEEDS-HUMAN: review, merge, deploy atas "go" (tasks 10.1).
- B4 NEEDS-HUMAN: AAB rilis bertanda tangan keystore CI (tasks 10.2); perangkat nyata.

## Catatan jujur
- Migrasi: `tasks.md` menyebut `0060_checkout.sql`; yang dibuat `0025_checkout.sql` (nomor berikutnya yang bebas).
- Setting `seller_reminder_offsets_sec` pada design.md tidak dibuat: timer pengingat 30% dan 70% dari `seller_response_timeout_sec` sudah ada di `worker::timers` (change notifications-worker) dan dipakai apa adanya.
- M05 (akun BLACKLISTED): spec menyebut 403 `ACCOUNT_BLACKLISTED`, tetapi auth-rbac-isolation sudah mematikan sesi akun non-ACTIVE sehingga permintaan ditolak 401 sebelum handler (lebih ketat; tidak ada order). Guard `account_guard` di handler tetap ada sebagai lapis kedua. Tes mengasersi 401.
- `PRICE_CHANGED` membawa quote baru di `error.details[0]` (`field=quote_id`, `issue=<id>`) karena envelope galat tidak punya badan tambahan.
- Quote memakai Redis (`quote:{id}`, `GETDEL`); bila Redis mati, quote/order menjawab 503 (gagal tertutup, sesuai aturan batas kritis).
- Quote yang ditolak pada guard T1 tetap terbakar (sudah di-`GETDEL`); klien membuat quote baru. Order yang ditolak tidak mengubah DB.
- Hari untuk batas harian = hari WIB; rate 3/menit memakai GCRA (`ORDER_CREATE_MINUTE`).
- Tes lama `auth-rbac-isolation` N08/M08 memakai `/buyer/cart` sebagai rute placeholder "belum ada"; diganti `/buyer/wishlist` karena rute itu kini nyata.
- Tes N06 (quote 301 dtk) memakai hook jam `E2E_TEST_HOOKS` (serial, `global.spec.ts`); jam GPS service tetap jam sistem.
