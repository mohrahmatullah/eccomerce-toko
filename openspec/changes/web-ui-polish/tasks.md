## 0. Gate 0 (mockup dan spec; tanpa kode di web/src)
- [x] 0.1 Audit kode web seller dan admin terhadap web-design-guidelines dan ui-ux-pro-max; temuan dengan berkas:baris di design.md
  - Verified 2026-12-12 on working tree of feature/web-ui-polish (commit hash in PR): 14 temuan (12 ditangani, 2 dicatat sebagai Open questions); setiap lokasi dibaca langsung dari kode
- [x] 0.2 Mockup mockups.html bagian "Web: dashboard seller dan admin": 16 layar x 360/768/1280, laci, sidebar diciutkan, keadaan memuat/kosong/galat, kontrol
  - Verified 2026-12-12 on working tree of feature/web-ui-polish (commit hash in PR): 56 bingkai dirender dengan Playwright dan diperiksa visual (dasbor, pesanan, detail pesanan, form produk, tabel pesanan, tabel toko, ringkasan admin, navigasi, keadaan); skrip overflow: 0 elemen melewati tepi bingkai
- [x] 0.3 OpenSpec change web-ui-polish (proposal, design, tasks, dod, dua spec) dan traceability
  - Verified 2026-12-12 on working tree of feature/web-ui-polish (commit hash in PR): openspec validate --all --strict, check-traceability.sh, check-test-inventory.sh lulus

## 1. Komponen bersama (web/src/lib/components)
- [ ] 1.1 TEST lalu implementasi Skeleton, EmptyState, ErrorState, PageHeader, StatCard (vitest; menggantikan KpiCard)
- [ ] 1.2 TEST lalu implementasi ResponsiveTable (urut, pilih, paginasi, kartu < 768, memuat, kosong, galat); hapus Table dan DataTable setelah semua halaman pindah
- [ ] 1.3 TEST lalu implementasi Drawer, SkipLink, dan Modal berbasis <dialog> (fokus masuk, Esc, fokus kembali)
- [ ] 1.4 Pemetaan token tabel di tailwind.config.ts; app.html lang="id"; SkipLink di +layout.svelte root; <main id="konten" tabindex="-1">

## 2. Seller
- [ ] 2.1 Pindahkan halaman terautentikasi ke (seller)/seller/(app)/ (satu commit, tanpa perubahan isi) dan perbarui resolve(); npm run check dan Playwright seller-landing-dashboard lulus
- [ ] 2.2 TEST lalu implementasi lib/nav-seller.ts dan SellerShell (bilah bawah, sidebar, lonceng, Akun sebagai hub) (C01, C07)
- [ ] 2.3 TEST lalu implementasi dasbor (C02, M01)
- [ ] 2.4 TEST lalu implementasi daftar dan detail pesanan (C03, N01, E01)
- [ ] 2.5 TEST lalu implementasi produk: daftar responsif dan form (C04)
- [ ] 2.6 TEST lalu implementasi Toko saya, notifikasi, sengketa, strike, akun (C05, C06)
- [ ] 2.7 Playwright e2e/tests/web-ui-polish/web.spec.ts bagian seller (C01-C07, N01, E01, M01)

## 3. Admin
- [ ] 3.1 TEST lalu implementasi AdminShell: sidebar, laci, rail, blok pengguna (C08, C13)
- [ ] 3.2 TEST lalu implementasi Ringkasan (C09)
- [ ] 3.3 Migrasi pesanan, toko, pembeli, sengketa, audit, flag fraud, ulasan, log WA ke ResponsiveTable (C10, N02, E02)
- [ ] 3.4 Detail toko, detail pembeli, detail pesanan, detail sengketa: PageHeader, bilah aksi lengket, dialog baru (C11)
- [ ] 3.5 Pengaturan, template WA, kategori, pengumuman, akun admin, laporan: PageHeader dan keadaan memuat/kosong/galat (C12)
- [ ] 3.6 Playwright bagian admin (C08-C13, N02, E02, M02)

## 4. Regresi terbatas dan penutup
- [ ] 4.1 Tes lama yang menyentuh halaman ini: vitest berkas yang diubah, Playwright admin-console, seller-landing-dashboard, hardening-release C09 (axe); npm run lint, check, build
- [ ] 4.2 Tangkapan layar nyata /seller dan /admin pada tiga lebar diperiksa
- [ ] 4.3 dod.md dilengkapi dengan bukti
