## ADDED Requirements

### Requirement: Landing pra-login penjual
Sistem SHALL menampilkan landing di web (`/`) dan di APK Penjual dengan hero ("Jualan ke tetangga sekitar, antar sendiri, terima tunai"), 3–4 keunggulan, cara kerja 4 langkah, ilustrasi radius, statistik dinamis dari `/public/stats`, FAQ, CTA "Daftar Sekarang" dan "Masuk" yang sticky, tautan unduh APK Penjual (Play Store, `PLAY_STORE_SELLER_URL` [VERIFY]) dan "Gunakan versi web"; seluruh teks id-ID dan mobile-first mulai 320 px.
**FRD**: SEL-LND-01

#### Scenario: Pengunjung web melihat landing lengkap
- **WHEN** pengunjung membuka `/` pada viewport 320 px
- **THEN** hero, keunggulan, cara kerja, FAQ, dan CTA sticky tampil dan tautan "Daftar Sekarang" menuju wizard registrasi
- **E2E**: seller-landing-dashboard-C01 (playwright; web)

#### Scenario: Pengunjung APK melihat landing
- **WHEN** calon penjual membuka APK Penjual tanpa sesi
- **THEN** layar Landing menampilkan `landing_hero`, `landing_cta_register`, `landing_cta_login`, `landing_web_link`
- **E2E**: seller-landing-dashboard-C06 (maestro; android)

### Requirement: Performa dan SEO landing
Sistem SHALL merender landing lewat SSR/prerender SvelteKit dengan meta SEO/OG dan mencapai LCP di bawah 2,5 dtk pada emulasi jaringan 4G [DERIVED parameter emulasi di `e2e/fixtures/network.ts`].
**FRD**: SEL-LND-01 (performa, SEO, WCAG AA)

#### Scenario: LCP dalam anggaran
- **WHEN** landing dimuat dengan emulasi 4G dan cache kosong
- **THEN** LCP terukur < 2500 ms dan HTML awal sudah memuat hero serta tag `og:title`
- **E2E**: seller-landing-dashboard-E06 (playwright; web)

### Requirement: Landing tahan gangguan dan dapat dipasang sebagai PWA
Sistem SHALL menyembunyikan bagian statistik tanpa pesan galat bila `/public/stats` gagal, SHALL menampilkan shell statis dari cache service worker saat offline, dan SHALL menyediakan `manifest.webmanifest` serta `sw.js` untuk PWA `/seller`.
**FRD**: SEL-LND-01 (EC), §7.5 Offline

#### Scenario: Statistik gagal
- **WHEN** `GET /public/stats` mengembalikan galat saat landing dibuka
- **THEN** bagian statistik tersembunyi dan halaman tidak menampilkan error
- **E2E**: seller-landing-dashboard-E01 (playwright; web)

#### Scenario: Offline setelah kunjungan pertama
- **WHEN** pengunjung yang sudah pernah membuka `/` kehilangan jaringan lalu memuat ulang
- **THEN** shell landing statis tetap tampil dari cache
- **E2E**: seller-landing-dashboard-E02 (playwright; web)

#### Scenario: PWA terpasang
- **WHEN** pengunjung membuka `/`
- **THEN** manifest valid tersedia dan service worker terdaftar
- **E2E**: seller-landing-dashboard-C09 (playwright; web)
