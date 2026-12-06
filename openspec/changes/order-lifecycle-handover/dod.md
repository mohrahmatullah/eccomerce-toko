# DoD order-lifecycle-handover (2026-12-06)

Verdict: PASS / NEEDS-HUMAN / N/A. Bukti = run langsung kecuali dicatat.

## Gate 0
- PASS: `[VERIFY]` `dispatch_radius_tolerance_m` ditetapkan 100 m `[DERIVED]`; keputusan apply di `design.md` ("Keputusan saat apply").

## Chapter A
- A1 PASS: `openspec validate order-lifecycle-handover --strict` valid.
- A2 PASS: unit domain (`order_state`, `pin`, `geo`, `clock`), `state_machine_props`, `order_schema` (3), `order_lifecycle_api` (16 tes integrasi: T2..T15, PIN, lockout, chat, IDOR/RBAC, Redis, admin) di DB baru.
- A3 PASS: `cargo test --workspace --no-fail-fast` hijau; `job_registry` diperbarui (`COMPLETE_ORDER` kini punya handler asli, placeholder diuji dengan `DISPUTE_SELLER_DEADLINE`).
- A4 PASS: `openapi/openapi.json` (89 -> 111 path), `schema.d.ts`, `gen_dart_api.py --check` bersih.
- A5 PASS: Playwright `e2e/tests/order-lifecycle-handover` (api: C01, N01-N05, E01-E05, M01-M04; web: C04, C05, N04, N05, M05) 20 lulus, dua kali berturut-turut; `auth-rbac-isolation` + `platform-foundation/M08` (74) hijau setelah N08/M08 diperbarui. Suite penuh tidak dijalankan ulang (berat).
- A6 PASS: M01 (IDOR 404), M02 (`FORBIDDEN_ROLE`), M03 (PIN tak sampai ke penjual/outbox), M04 (nomor tersembunyi sampai ACCEPTED), M05 (SUPPORT_VIEWER 403 + tombol hilang).
- A7 PASS: `cargo fmt --check`, `clippy --workspace --all-targets -D warnings`, `cargo sqlx prepare --check`, `npm run lint/check/test` (82), `flutter analyze` buyer dan seller bersih; tes Flutter buyer 7 baru, seller 9 baru.
- A5m PASS: APK debug `dev` buyer dan seller terbangun; Maestro C02, C03, N06, N07, E06, E07, E08 lewat `scripts/e2e-orders.sh all`, dua kali hijau di emulator API 35.
- A6m PARTIAL: pemindaian QR kamera nyata tidak otomatis di emulator (jalur server QR sama dengan PIN, diuji di Playwright/Rust): NEEDS-HUMAN. Alarm memakai bunyi sistem berulang saat app terbuka; notifikasi FCM prioritas tinggi saat app mati butuh perangkat/FCM nyata: NEEDS-HUMAN. `FLAG_SECURE` diuji lewat kanal (tes widget), bukan tangkapan layar nyata.
- A8 PASS: `docs/orders.md` baru, `docs/settings.md` diperbarui.

## Chapter B
- B1 NEEDS-HUMAN: tidak ada keputusan hukum baru.
- B2 NEEDS-HUMAN: pembacaan layar pesanan sebagai pengguna nyata; perbandingan dengan mockup.
- B3 NEEDS-HUMAN: review, merge, deploy `staging` lalu `prod` (tasks 9.1).
- B4 NEEDS-HUMAN: AAB rilis dengan keystore CI dan Play internal track (tasks 9.2).

## Catatan jujur
- Tes `tasks.md` 3.x digabung di `order_lifecycle_api.rs`, bukan satu berkas per tugas. Migrasi bernomor `0026`.
- Web memakai polling 15 dtk, bukan klien SSE (EventSource tidak mengirim `Authorization`); SSE server tersedia dan diuji.
- Salah audience di `/seller/*` dan `/buyer/*` = `FORBIDDEN_ROLE` (konvensi change sebelumnya); N08/M08 lama diperbarui karena `/seller/orders` kini nyata.
- Seed flow Maestro memakai `e2e/support/seed-order.mjs` (psql + API) lewat `scripts/e2e-orders.sh`; flow tidak bisa dijalankan tanpa wrapper itu. Limit OTP per-IP emulator: restart backend E2E antar run.
- Kendala Flutter/Android: identifier `Semantics` basi saat tombol berganti di posisi sama; diatasi dengan `ValueKey(id)`. Kontrol nonaktif diekspos lewat `Semantics(enabled:)` pada pembungkus.
- Flow Maestro `N06`/`E08` memeriksa `enabled: false` pada pembungkus semantik tersebut.
