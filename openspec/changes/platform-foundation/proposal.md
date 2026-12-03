## Why
Semua change lain bergantung pada fondasi yang sama: skema database, pengaturan global, konvensi API, mesin rate limit, cache Redis, antrean job, dan kerangka CI. Tanpa fondasi yang diputuskan lebih dulu, tiap modul akan membuat konvensinya sendiri dan membuka celah (race status order, order ganda, brute force OTP/PIN).

## What Changes
- Migrasi `sqlx` untuk seluruh DDL FRD §5.2 (enum, tabel, indeks GiST/GIN, trigger transisi order termasuk T21, REVOKE append-only), seed §5.4 dan CLI `admin:create`.
- Pengaturan global §4.0 (ditambah key `[DERIVED]` dari `frd-review.md`) dengan validasi rentang, riwayat, dan cache Redis.
- Konvensi API §6.1: envelope, kode galat, header klien, `426`, `503`, paginasi keyset, idempotensi, validasi `deny_unknown_fields`, header keamanan, CORS, batas ukuran/waktu.
- Endpoint publik §6.4 dan operasional §6.9, tipe bersama §6.2 dan pembangkitan `openapi/openapi.json`.
- Mesin rate limit Redis (GCRA) matriks §6.10 dan registry kunci Redis §1.5 dengan degradasi ke DB.
- Runner job Postgres (`SKIP LOCKED`), mode `api|worker|all`, housekeeping SYS-05, `infra/docker-compose.yml`, `.env.example`, CI, runbook, dan anggaran NFR §7.5.

## Non-goals
- Logika autentikasi dan RBAC (change `auth-rbac-isolation`), karena butuh fondasi ini lebih dulu.
- Handler job bisnis (auto-cancel, outbox, dispute) dan pengirim WA/FCM (change `notifications-worker` dan change domain); di sini hanya runner dan housekeeping.
- Aplikasi Flutter dan SvelteKit (change berikutnya); change ini hanya backend dan infra.
- Semua hal di luar cakupan v1 FRD §7.8 (escrow, iOS, kurir pihak ketiga).

## Impact
- Pages per role: tidak ada halaman UI; seluruh akseptansi lewat HTTP API.
- APIs / events / data: `/public/config`, `/public/stats`, `/public/categories`, `/healthz`, `/readyz`, `/metrics`, `/openapi.json`; seluruh tabel §5.2; tabel `jobs`, `idempotency_keys`, `system_settings(_history)`.
- Modules called, events published or consumed: publish `ch:settings`; job queue dipakai semua change berikut.
- Builds on (accepted specs, active changes): tidak ada (change pertama). Dipakai oleh seluruh 15 change lain.
- Platforms: web/api (Playwright `request` fixture); tidak ada layar mobile.
- E2E scenarios: 15 C, 10 N, 10 E, 10 M (Playwright `request` fixture untuk 25 skenario berbasis HTTP; 20 skenario DB/worker/k6 dijalankan lewat `cargo test` dan k6 karena tidak ada permukaan HTTP/UI pada change ini)

## Risks
- Trigger DB dan `OrderStateMachine` Rust bisa tidak sinkron: tes pasangan sah/tidak sah dari satu tabel sumber (T1–T21) di kedua lapisan.
- Redis mati menurunkan perlindungan: limit kritis fail-closed, tes degradasi wajib.
- Key `[DERIVED]` menambah angka di luar FRD: ditandai dan dicatat di `frd-review.md`; `[VERIFY]` A10 dan A5 ditutup sebelum apply bagian terkait.
