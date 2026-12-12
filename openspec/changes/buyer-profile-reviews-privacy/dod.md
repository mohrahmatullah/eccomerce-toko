# DoD buyer-profile-reviews-privacy (2026-12-11, commit 2bf5894)

## Gate 0
- PASS: design.md lengkap. Nilai [VERIFY] (`dpo_contact`, versi hukum, angka retensi) milik pemilik (0.2).

## Chapter A
- A1 PASS: `openspec validate buyer-profile-reviews-privacy --strict` valid.
- A2 SEBAGIAN: tes HTTP ditulis dulu dan terlihat gagal (buyer_profile 4 dari 5 awal gagal, reviews 4 dari 4); `migrations_privacy`, tes db/worker dan Flutter ditulis setelah atau bersama kode, fase merah tidak tercatat.
- A3 PASS: `cargo test --workspace -j 2 --no-fail-fast` 461 passed, 0 failed (setelah memperbaiki `foundation_seed` 75 -> 83 key dan katalog error 51 -> 53).
- A4 PASS: OpenAPI diregenerasi; `gen_dart_api.py --check` exit 0; `cargo sqlx prepare --check` OK (kueri runtime, bukti lemah).
- A5 PASS: Playwright `buyer-profile-reviews-privacy` 17 tes (api 11, global 3, web 2 + ...), `--workers=1 --no-deps`, hijau dua kali (51.7 s, 42.1 s). Run penuh `npx playwright test` tidak dijalankan (cart-checkout-cod C03 diketahui gagal, di luar change).
- A5m PASS (Verified 2026-12-12 on 96ff657): APK dibangun; Maestro C01, C02, C03, C06, C07, C08, C09, E07 lulus 8/8 dua putaran berturut-turut via `scripts/e2e-buyer-profile.sh all`. C06 pernah gagal sekali pada putaran awal (intermiten, tidak terulang pada tiga putaran terakhir).
- A6 PASS: IDOR 404 (ekspor, order, ulasan), peran 403 (penjual mengulas, mediator moderasi), 426 versi lama, 403 CONSENT_REQUIRED.
- A7 PASS: fmt, clippy -D warnings, lint:routes, sql_concat_lint; web lint + svelte-check 0 error + vitest 135; flutter analyze bersih; Flutter buyer 132, seller 117.
- A8 PASS: `docs/privacy.md`, `docs/runbooks/data-incident.md`, `scripts/check-runbooks.sh` (OK, ditambahkan ke CI).

## Chapter B
- B1 NEEDS-HUMAN: `dpo_contact`, versi TOS/privasi final, teks hukum.
- B2 NEEDS-HUMAN: penanggung jawab insiden dan DPO di runbook ([VERIFY]).
- B3 NEEDS-HUMAN: review, merge, deploy (9.1).
- B4 NEEDS-HUMAN: AAB dengan keystore CI.

## Catatan jujur
- Berkas tes backend digabung: migrations_privacy, buyer_profile, reviews, privacy_jobs (tasks.md menyebut berkas terpisah).
- Gerbang konsen hanya untuk pembeli; penjual hanya force-update (A67). Ekspor penjual minimal (A70).
- Tema gelap diaudit dan diperbaiki 2026-12-11 (A74, commit f45ab7e: token `dark-*`, `app_theme_contrast_test.dart` 13 tes, buyer 159 tes lulus). Tidak ada menu nav admin (A71). `schema.d.ts` diregenerasi (83ac9dd); tipe respons tetap tulisan tangan (A72/A86 PARTIAL).
- Waktu E2E: tes global (N07, E04, M04) mengubah setting lalu mengembalikannya; jalan serial.
- Tes Dio di widget test memakai `runAsync` karena fake async.
- Task terbuka: 0.2, 7m.2-7m.4, 9.1, 10.1.
