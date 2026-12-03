## Why
Admin memerlukan satu pusat kendali web (`/admin`) untuk memantau KPI, mengelola pembeli, pengaturan global, akun admin, audit, laporan, dan pengumuman, dengan hak akses berbeda per sub-peran. Tanpa shell yang menegakkan matriks RBAC (FRD §2.2) di layar dan di API, aksi sensitif bisa dilakukan peran yang salah. FRD: ADM-DASH-01, ADM-USR-01, ADM-CFG-01, ADM-ACC-01, ADM-AUD-01, ADM-ANN-01, ADM-REP-01.

## What Changes
- Menambah shell SvelteKit `/admin` (layout, navigasi per sub-peran, guard rute, halaman login/MFA sebagai UI, `hooks.server.ts` untuk CSP nonce dan CSRF).
- Menambah dashboard ringkasan `GET /admin/dashboard/summary`.
- Menambah manajemen pembeli (`/admin/buyers`, `/admin/users/{id}/suspend|activate|blacklist`, blokir perangkat, tombol reset strike khusus SUPER_ADMIN).
- Menambah pengaturan global `/admin/settings*` (validasi rentang §4.0, riwayat, rollback satu klik, optimistic version) dan langkah verifikasi ulang (re-auth) untuk aksi sensitif.
- Menambah kelola akun admin, audit log read-only + ekspor, laporan CSV, dan pengumuman banner.
- Entri menu untuk Toko, Pesanan, Sengketa, Log WA, Template WA, Kategori, Ulasan hanya tautan ke halaman milik change lain.

## Non-goals
- Logika autentikasi admin (login, TOTP, sesi): milik `auth-rbac-isolation`.
- Halaman Toko (ADM-STO-01), Pesanan (ADM-ORD-01), Sengketa (ADM-DSP-01), Log WA (ADM-WA-01), Template WA (ADM-CFG-02), Kategori (ADM-CAT-01): change lain.
- Efek strike dan endpoint `strikes/reset`: milik `fraud-reputation`; di sini hanya tombol.
- Menampilkan banner pengumuman di aplikasi Flutter: tidak ada konsumen di FRD v1; hanya API publik disediakan [ASSUMPTION].

## Impact
- Pages per role: SUPER_ADMIN, OPS_ADMIN, DISPUTE_MEDIATOR, SUPPORT_VIEWER: `/admin/dashboard`, `/admin/buyers`, `/admin/settings`, `/admin/admins`, `/admin/audit`, `/admin/reports`, `/admin/announcements` (sesuai matriks di design.md).
- APIs / events / data: `/admin/dashboard/summary`, `/admin/buyers*`, `/admin/users/{id}/*`, `/admin/settings*`, `/admin/admins`, `/admin/audit-logs`, `/admin/reports/*`, `/admin/announcements*`, `/public/announcements` [DERIVED], `/admin/auth/reauth` [DERIVED]; tabel `system_settings`, `system_settings_history`, `admin_audit_logs`, `announcements` [DERIVED].
- Modules called: auth (sesi admin, TOTP), fraud-reputation (strike reset), platform-foundation (settings registry, Redis `ch:settings`).
- Builds on: `platform-foundation`, `auth-rbac-isolation`.
- Platforms: web only (Playwright, termasuk `request` untuk penolakan API).
- E2E scenarios: 9 C, 6 N, 5 E, 6 M (Playwright web/API).

## Risks
- Matriks menu per sub-peran ambigu di FRD untuk Toko/Pengumuman bagi mediator: diputuskan di design.md [ASSUMPTION], diuji matriks M01–M03.
- Rollback setting dapat melanggar rentang baru: rollback melewati validasi yang sama.
- CSV injection pada ekspor: sel diawali `=`,`+`,`-`,`@` di-escape (E04).
