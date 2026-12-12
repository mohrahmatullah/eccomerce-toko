## 0. Gate 0 (mockup dan spec; tanpa kode di web/src)
- [x] 0.1 Audit kode web seller dan admin terhadap web-design-guidelines dan ui-ux-pro-max; temuan dengan berkas:baris di design.md
  - Verified 2026-12-12 on working tree of feature/web-ui-polish (commit hash in PR): 14 temuan (12 ditangani, 2 dicatat sebagai Open questions); setiap lokasi dibaca langsung dari kode
- [x] 0.2 Mockup mockups.html bagian "Web: dashboard seller dan admin": 16 layar x 360/768/1280, laci, sidebar diciutkan, keadaan memuat/kosong/galat, kontrol
  - Verified 2026-12-12 on working tree of feature/web-ui-polish (commit hash in PR): 56 bingkai dirender dengan Playwright dan diperiksa visual (dasbor, pesanan, detail pesanan, form produk, tabel pesanan, tabel toko, ringkasan admin, navigasi, keadaan); skrip overflow: 0 elemen melewati tepi bingkai
- [x] 0.3 OpenSpec change web-ui-polish (proposal, design, tasks, dod, dua spec) dan traceability
  - Verified 2026-12-12 on working tree of feature/web-ui-polish (commit hash in PR): openspec validate --all --strict, check-traceability.sh, check-test-inventory.sh lulus

## 1. Komponen bersama (web/src/lib/components)
- [x] 1.1 TEST lalu implementasi Skeleton, EmptyState, ErrorState, PageHeader, StatCard (vitest; menggantikan KpiCard)
  - Verified 2026-12-12 on 2459d26: states.test.ts 8 tes (Skeleton, EmptyState, ErrorState, PageHeader, StatCard); KpiCard dihapus
- [x] 1.2 TEST lalu implementasi ResponsiveTable (urut, pilih, paginasi, kartu < 768, memuat, kosong, galat); hapus Table dan DataTable setelah semua halaman pindah
  - Verified 2026-12-12 on 2459d26: ResponsiveTable.test.ts 13 tes (urut, pilih, paginasi, kartu <768, memuat/kosong/galat); Table, DataTable dihapus dan tak ada impor tersisa (svelte-check 0 error)
- [x] 1.3 TEST lalu implementasi Drawer, SkipLink, dan Modal berbasis <dialog> (fokus masuk, Esc, fokus kembali)
  - Verified 2026-12-12 on 2459d26: shell.test.ts 6 tes (Drawer, SkipLink, Modal <dialog>: fokus masuk, Esc, fokus kembali); E2E C11, C13 lulus
- [x] 1.4 Pemetaan token tabel di tailwind.config.ts; app.html lang="id"; SkipLink di +layout.svelte root; <main id="konten" tabindex="-1">
  - Verified 2026-12-12 on 2459d26: tailwind height/width token baru; app.html lang="id"; SkipLink dan main#konten dipasang di SellerShell, AdminShell, layout (auth) dan login admin (bukan layout root: agar satu main per halaman, lihat design.md)

## 2. Seller
- [x] 2.1 Pindahkan halaman terautentikasi ke (seller)/seller/(app)/ (satu commit, tanpa perubahan isi) dan perbarui resolve(); npm run check dan Playwright seller-landing-dashboard lulus
  - Verified 2026-12-12 on 2459d26: halaman dipindah ke (app) tanpa ubah isi; npm run check 0 error; seller-landing-dashboard lulus (bagian 30 tes regresi)
- [x] 2.2 TEST lalu implementasi lib/nav-seller.ts dan SellerShell (bilah bawah, sidebar, lonceng, Akun sebagai hub) (C01, C07)
  - Verified 2026-12-12 on 2459d26: nav-seller.test.ts + SellerShell.test.ts 11 tes; E2E C01, C07 lulus
- [x] 2.3 TEST lalu implementasi dasbor (C02, M01)
  - Verified 2026-12-12 on 2459d26: dashboard/page.test.ts; E2E C02, M01 lulus
- [x] 2.4 TEST lalu implementasi daftar dan detail pesanan (C03, N01, E01)
  - Verified 2026-12-12 on 2459d26: orders page.test.ts dan orders/[id] page.test.ts; E2E C03, N01, E01 lulus
- [x] 2.5 TEST lalu implementasi produk: daftar responsif dan form (C04)
  - Verified 2026-12-12 on 2459d26: ProductForm.test.ts + products page.test.ts; E2E C04 lulus (produk tetap kartu grid, spec diselaraskan)
- [x] 2.6 TEST lalu implementasi Toko saya, notifikasi, sengketa, strike, akun (C05, C06)
  - Verified 2026-12-12 on 2459d26: tes halaman toko, notifikasi, sengketa, strike, akun; E2E C05, C06 lulus
- [x] 2.7 Playwright e2e/tests/web-ui-polish/web.spec.ts bagian seller (C01-C07, N01, E01, M01)
  - Verified 2026-12-12 on 2459d26: web.spec.ts bagian seller C01-C07, N01, E01, M01: lulus (20/20 seluruh spec, chromium, workers=1)

## 3. Admin
- [x] 3.1 TEST lalu implementasi AdminShell: sidebar, laci, rail, blok pengguna (C08, C13)
  - Verified 2026-12-12 on 2459d26: AdminShell.test.ts; E2E C08, C13 lulus (kontras nav aktif diperbaiki setelah axe)
- [x] 3.2 TEST lalu implementasi Ringkasan (C09)
  - Verified 2026-12-12 on 2459d26: admin dashboard page.test.ts (StatCard kpi-*); E2E C09 lulus
- [x] 3.3 Migrasi pesanan, toko, pembeli, sengketa, audit, flag fraud, ulasan, log WA ke ResponsiveTable (C10, N02, E02)
  - Verified 2026-12-12 on 2459d26: semua tabel admin memakai ResponsiveTable (testid lama dipertahankan); vitest 41 berkas/205 tes lulus; E2E C10, N02, E02 lulus
- [x] 3.4 Detail toko, detail pembeli, detail pesanan, detail sengketa: PageHeader, bilah aksi lengket, dialog baru (C11)
  - Verified 2026-12-12 on 2459d26: detail toko/pembeli/pesanan/sengketa memakai ErrorState + Skeleton; E2E C11 lulus
- [x] 3.5 Pengaturan, template WA, kategori, pengumuman, akun admin, laporan: PageHeader dan keadaan memuat/kosong/galat (C12)
  - Verified 2026-12-12 on 2459d26: pengaturan, template WA, kategori, pengumuman, akun admin memakai ResponsiveTable/ErrorState; E2E C12 lulus
- [x] 3.6 Playwright bagian admin (C08-C13, N02, E02, M02)
  - Verified 2026-12-12 on 2459d26: web.spec.ts bagian admin C08-C13, N02, E02, M02: lulus (20/20)

## 4. Regresi terbatas dan penutup
- [x] 4.1 Tes lama yang menyentuh halaman ini: vitest berkas yang diubah, Playwright admin-console, seller-landing-dashboard, hardening-release C09 (axe); npm run lint, check, build
  - Verified 2026-12-12 on 2459d26: vitest src/lib/components + src/routes 41 berkas/205 tes; npm run lint (prettier, eslint, budget) bersih; npm run check 0 error; npm run build selesai; Playwright admin-console + seller-landing-dashboard + hardening-release (axe) 30 lulus; 8 spec tambahan terkait seller/admin 32 lulus
- [x] 4.2 Tangkapan layar nyata /seller dan /admin pada tiga lebar diperiksa
  - Verified 2026-12-12 on 2459d26: 21 tangkapan layar nyata (seller dasbor/pesanan/produk/toko, admin ringkasan/pesanan/pengaturan x 360/768/1280) di evidence/; dilihat langsung, tanpa scroll horizontal
- [x] 4.3 dod.md dilengkapi dengan bukti
  - Verified 2026-12-12 on 2459d26: dod.md dilengkapi
