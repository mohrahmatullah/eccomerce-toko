# DoD admin-console (2026-12-11, commit ab7cbc6)

## Gate 0
- PASS: design.md lengkap. Deviasi dari spesifikasi dicatat A77 (re-auth password, bukan TOTP/`X-Reauth-Token`), A78 (matriks menu, 14 entri).

## Chapter A
- A1 PASS: `openspec validate admin-console --strict` (lihat laporan akhir).
- A2 SEBAGIAN: tes backend ditulis sebelum kode dan terlihat gagal untuk endpoint (settings, rollback, dashboard, buyers, admins, audit, announcements, reports, `GET /me` admin_role). Migrasi 0031 (1.1) ditulis sebelum run merah pertama: test-first tidak terbukti. 1.2 dan 2.1 dicakup tes yang sudah ada (`foundation_append_only`, `foundation_settings`). Tes web ditulis bersama komponen; fase merah web tidak dicatat.
- A3 PASS: `cargo test --workspace` 478 lulus. Satu run menunjukkan 8 gagal (buyer_profile) karena "failed to connect to setup test database: UnexpectedEof"; file itu diulang: 8 + 4 lulus. Bukan regresi kode.
- A4 PASS: openapi diregenerasi (diff bersih), `gen_dart_api.py` dijalankan (AuthUser.adminRole), `cargo sqlx prepare --check` OK (kueri runtime, bukti lemah). `flutter analyze` belum diverifikasi setelah perubahan model.
- A5 PASS: Playwright `admin-console` 20 tes (api 7, global 1, web 12), `--workers=1 --no-deps`, hijau dua kali (39.6 s, 22.1 s). Regresi: `auth-rbac-isolation` M05/M08/C04/C05/M07/N11 + web fraud, buyer-profile, disputes, store-onboarding: 34 lulus. Run penuh `npx playwright test` belum dijalankan.
- A5m N/A: tidak ada layar mobile.
- A6 PASS: IDOR/peran: SUPPORT 403 FORBIDDEN_ROLE, token pembeli 403 AUDIENCE_MISMATCH, tanpa CSRF 403, tanpa re-auth 401, non-BUYER 404.
- A7 PASS: cargo fmt, clippy -D warnings, web lint (prettier+eslint+budget), svelte-check 0 error, vitest 171.
- A8 PASS: `docs/admin-permissions.md`.

## Chapter B
- B1 NEEDS-HUMAN: review, merge, deploy (8.1, 9.1).
- B2 A79 CLOSED (halaman flag fraud dibuat, c4ebbfe); A86 PARTIAL: `schema.d.ts` diregenerasi (83ac9dd) tetapi tipe respons konsol tetap tulisan tangan karena OpenAPI backend tidak memuat badan respons.

## Catatan jujur
- Re-auth memakai password (mekanisme auth yang ada), bukan TOTP; skenario N03/N04 diuji dengan perilaku itu.
- E2E E02 (SUPER terakhir) sengaja tetap tidak ada (A87): basis E2E bersama punya banyak SUPER aktif; menonaktifkan semuanya merusak data bersama dan tes lain, jadi dicakup tes integrasi `admin_accounts_lifecycle_and_last_super_guard`.
- Menu pesanan, toko, sengketa, log WA, flag fraud, ulasan, template WA, kategori kini dibuka satu per satu oleh E2E C10 (2026-12-11, c4ebbfe), hijau dua kali (32.4 s, 19.4 s; `--no-deps --workers=1`, 14 tes web). C10 menemukan panik `GET /admin/orders` pada batas waktu NULL (A102), diperbaiki. Halaman flag fraud dibuat (A79) dengan E2E C11 dan vitest 5 tes.
- Tema/kontras admin belum diaudit WCAG otomatis.
- Task terbuka: 8.1, 9.1.
