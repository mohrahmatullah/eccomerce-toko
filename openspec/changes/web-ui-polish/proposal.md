## Why
Web `/seller` (PWA) dan `/admin` berfungsi, tetapi tampilannya belum setara dengan aplikasi mobile yang sudah dirapikan (mobile-ui-polish, mobile-auth-ui-polish, mobile-screens-ui-polish). Audit kode 2026-12-12 (daftar lengkap di design.md) menemukan: penjual tidak punya kerangka navigasi (tiap halaman berdiri sendiri dan hanya dasbor yang memuat tautan menu); tabel admin hanya menggulir mendatar di layar sempit; 20 keadaan memuat berupa teks polos tanpa `role="status"`; dialog tanpa perangkap fokus; tanpa tautan lewati ke konten; `<html lang="en">` untuk konten bahasa Indonesia; tautan tanpa cincin fokus; target sentuh menu admin sekitar 36 px; angka uang penjual tidak tabular. Pemilik meminta tampilan web dashboard seller dan admin yang rapi, responsif, dan nyaman dipakai (2026-12-12). FRD: SEL-DASH-01, SEL-ORD-01/02, SEL-PRD-01/02, SEL-STO-02/04, SEL-NTF-01, SEL-DSP-01, ADM-DASH-01, ADM-ORD-01, ADM-STO-01, ADM-DSP-01, ADM-AUD-01, ADM-CFG-01, NFR-06, NFR-07.

## What Changes
- Kerangka seller: bilah bawah 5 tab di bawah 768 px, sidebar mulai 768 px, ikon lonceng di bilah atas; Sengketa, Strike, Sesi perangkat dijangkau dari Akun pada ponsel.
- Kerangka admin: sidebar hijau tua mulai 1024 px, laci (drawer) di bawahnya, opsi sidebar diciutkan (rail 72 px).
- Komponen bersama (satu sumber): `ResponsiveTable` (tabel mulai 768 px, kartu di bawahnya; menggantikan `Table` dan `DataTable` yang kembar), `PageHeader`, `StatCard`, `EmptyState`, `ErrorState`, `Skeleton`, `SellerShell`, `AdminShell`, `Drawer`, `SkipLink`; `Modal` menjadi `<dialog>` bawaan (fokus terperangkap, Esc, kembalikan fokus).
- Semua halaman seller dan admin memakai `PageHeader`, keadaan memuat (kerangka), kosong, dan galat dengan Coba lagi.
- Aksesibilitas: tautan lewati, `lang="id"`, cincin fokus di semua tautan, target sentuh 44 px, angka tabular, `role="status"` pada memuat.
- Mockup `design-system/daridanke/mockups.html`: bagian "Web: dashboard seller dan admin" (16 layar x 3 lebar, keadaan, navigasi, kontrol).

## Non-goals
- Kontrak API, DTO, `openapi.json`, backend, logika bisnis, dan URL (grup rute SvelteKit tidak mengubah URL).
- Landing pra-login (`/`) dan halaman auth (`login`, `register`, `forgot`, `mfa`) selain mengikuti `lang`, tautan lewati, dan fokus.
- Sinkronisasi filter ke URL, tema gelap, dan angka tab per status dari endpoint baru (dicatat di Open questions).

## Impact
- Pages per role: SELLER: dashboard, orders, orders/[id], products, products/new, products/[id], store, notifications, disputes, disputes/[id], strikes, account. ADMIN: seluruh halaman `(app)`.
- APIs / events / data: tidak ada perubahan.
- Modules called: seller-landing-dashboard, admin-console, hardening-release (NFR-07).
- Platforms: web; E2E: Playwright (`e2e/tests/web-ui-polish/`) dan vitest untuk komponen.

## Risks
- Memindahkan rute seller ke grup `(app)` mengubah path file dan tipe `resolve()` (URL tetap). Mitigasi: pemindahan satu commit sendiri, `npm run check` dan Playwright seller-landing-dashboard dijalankan setelahnya.
- Tabel ganda (tabel + kartu) bila dua-duanya dirender menggandakan `data-testid`. Mitigasi: hanya satu yang dirender (`MediaQuery` dari `svelte/reactivity`); tes lama yang memakai `dt-row` dan locator role tetap valid.
- Angka tab status (mis. Menunggu 2) tidak punya endpoint; ditampilkan hanya bila dapat dihitung dari data termuat.
