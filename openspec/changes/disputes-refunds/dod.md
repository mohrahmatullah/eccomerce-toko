# DoD disputes-refunds (2026-12-06)

Verdict: PASS / NEEDS-HUMAN / N/A. Bukti = run langsung kecuali dicatat.

## Gate 0
- PASS: `[VERIFY]` re-auth keputusan mediator diputuskan (`require_reauth` hanya di `/decision`); keputusan apply di `design.md` ("Keputusan saat apply").

## Chapter A
- A1 PASS: `openspec validate disputes-refunds --strict` valid.
- A2 PASS: `dispute_api` (28), `dispute_rules` (12), `migrations_disputes` (3), `settings_disputes` (2), `state_machine_props` (+dispute edges) di DB baru.
- A3 PASS: `cargo test --workspace --no-fail-fast` hijau setelah memperbarui hitungan seed (59 setting), katalog galat (51) dan `KEYS` skema.
- A4 PASS: `openapi/openapi.json` identik dengan hasil regenerasi, `schema.d.ts` diregenerasi, `gen_dart_api.py --check` bersih.
- A5 PASS: Playwright `e2e/tests/disputes-refunds` (api 16: C01, N01-N04, E01-E06, M01-M04, M06; web 4: C04, C05, N05, M05) 20 lulus, dua kali. Suite Playwright penuh tidak dijalankan (berat); satu run penuh tanpa `--no-deps` menunjukkan kegagalan di `notifications-worker` karena port stub dipindah ke 9101 (lingkungan, bukan kode).
- A6 PASS: E01/M03 IDOR 404, peran salah 403, SUPPORT_VIEWER tak bisa memutuskan, bukti hanya untuk pihak terkait.
- A7 PASS: `cargo fmt --check`, clippy `-D warnings`, `cargo sqlx prepare --check`, web lint/check (0 error)/vitest (108), `flutter analyze` bersih, tes Flutter buyer dan seller 106 masing-masing (7 dan 6 baru).
- A5m PASS: APK debug `dev` buyer dan seller terbangun; Maestro C02, C03, N06, E07 lewat `scripts/e2e-disputes.sh`, dua kali hijau di emulator API 35.
- A6m PARTIAL: pemilihan foto dari galeri sistem tidak diotomasi Maestro; unggah dan antre ulang "Mengunggah ulang…" diuji di widget test, E07 Maestro hanya memeriksa perilaku offline form. Unggah bukti nyata: NEEDS-HUMAN.
- A8 PASS: `docs/disputes.md` baru, `docs/settings.md` diperbarui, `openspec/frd-review.md` A44-A48.

## Chapter B
- B1 NEEDS-HUMAN: keputusan owner atas A44 (sanggahan pembeli yang diterima belum dimodelkan).
- B2 NEEDS-HUMAN: pembacaan layar sengketa sebagai pengguna nyata, perbandingan dengan mockup.
- B3 NEEDS-HUMAN: review, merge, deploy `staging` lalu `prod` (tasks 8.1).
- B4 NEEDS-HUMAN: AAB rilis dengan keystore CI dan Play internal (tasks 8.2).

## Catatan jujur
- Use case ada di `crates/db/src/dispute_flow.rs`, bukan `services/`; tes backend digabung di `dispute_api.rs`, bukan satu berkas per tugas. Migrasi `0027`.
- Form komplain mobile tidak punya pemilih item per baris (JSON pesanan pembeli belum mengekspos `order_item_id`); nominal dan alasan saja.
- Port stub WA/FCM di `playwright.config.ts` bisa diganti lewat `STUB_PORT` karena 9100 di host ini dipakai Dart DevTools.
- Seed Maestro: `e2e/support/seed-order.mjs` (tahap `delivered`/`disputed`) lewat `scripts/e2e-disputes.sh`. Restart backend E2E antar run (limit OTP per IP).
