# DoD seller-landing-dashboard (2026-12-11, commit e22a4be)

## Gate 0
- PASS: design.md lengkap, Open questions: None. URL Play Store nyata (0.2) masih milik pemilik.

## Chapter A
- A1 PASS: `openspec validate seller-landing-dashboard --strict` (lihat hasil di bawah).
- A2 PASS (sebagian): setiap requirement punya tes; urutan "tes dulu, terlihat gagal" tidak diverifikasi ulang (kode sudah ada).
- A3 PASS: tes targeted di DB bersih: seller_workspace_api 4/4, notifications_api 11/11, migrations_notifications 6/6, seller_reminders 3/3, seller_auto_close 3/3. `cargo test --workspace` penuh TIDAK dijalankan.
- A4 PASS: `openapi` identik hasil regenerasi; `gen_dart_api.py --check` exit 0; `cargo sqlx prepare --check` selesai tanpa galat (kueri runtime, tidak ada `.sqlx`, jadi bukti lemah).
- A5 PASS: Playwright `seller-landing-dashboard` 20 tes (api 5 + web 15), `--no-deps --workers=1`, hijau dua kali (20.1 s, 19.8 s). Catatan: Chromium harus dipasang (`npx playwright install chromium`) di mesin ini.
- A5 CATATAN: run penuh `npx playwright test` gagal pada `cart-checkout-cod/api.spec.ts` C03 (eligibility), dua kali; di luar change ini, belum diselidiki, sehingga project web/global tidak jalan pada run itu.
- A6 PASS: IDOR 404, `store_id` diabaikan, penolakan peran/audience (E2E N04, M02, N02; backend `notifications_list_read_idor_and_roles`).
- A5m NEEDS-HUMAN/belum diverifikasi: APK debug tidak dibangun dan Maestro C06-C08 tidak dijalankan di sesi ini.
- A6m belum diverifikasi (izin, offline, push di perangkat).
- A7a sebagian: lint web (prettier + budget 51.4 KB dari 120 KB) bersih; kontras logo belum dicek (tasks 3.0).
- A7 PASS: `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, `lint:routes` OK; web `check` 0 error; `flutter analyze` bersih; web vitest 131; Flutter seller 113.
- A8 PASS: `docs/seller-workspace.md` ada.

## Chapter B
- B1 NEEDS-HUMAN: `PLAY_STORE_SELLER_URL` (0.2).
- B2 NEEDS-HUMAN: layar dibaca sebagai penjual nyata.
- B3 NEEDS-HUMAN: review, merge, deploy (9.1).
- B4 NEEDS-HUMAN: AAB bertanda tangan `seller.jks` CI, Play internal (9.2).

## Catatan jujur
- Berkas tes backend yang disebut tasks.md (`seller_dashboard*.rs`, `seller_notifications.rs`, `seller_role_guard.rs`, `migrations_notif_reads.rs`) tidak ada; tes digabung di `seller_workspace_api.rs`/`notifications_api.rs`.
- `login.test.ts` dan `forgot.test.ts` (3.4) belum ada; halaman dicakup E2E.
- Task terbuka: 0.2, 3.0, 3.4, 7m.2-7m.4, 8.1, 9.1, 9.2, 10.1.
