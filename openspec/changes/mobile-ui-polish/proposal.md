## Why
Beranda APK Penjual setelah login hanya berisi sapaan dan sepuluh tombol teks (`mobile-seller/lib/features/home/presentation/home_page.dart`), tanpa hierarki, status toko, angka, atau navigasi; Beranda Pembeli memuat ikon aksi, chip, dan tombol Keluar dalam satu `ListView`. Tema (`app_theme.dart`) hanya mengatur warna dan tombol, sehingga kartu, AppBar, kolom isian, chip, dan daftar memakai bawaan Material yang tidak seragam. Pemilik meminta tampilan awal penjual diperbaiki dan seluruh tata letak kedua APK dirapikan (2026-12-12). FRD: SEL-ORD-01, SEL-STO-01, BUY-DISC-01 (tanpa kebutuhan baru; perubahan presentasi).

## What Changes
- Tema bersama diperkaya di kedua app dari token yang ada: AppBar datar, kartu bayangan lembut tanpa garis, kolom isian terisi radius 12, tombol tinggi 48, chip, bilah navigasi, daftar, snackbar, transisi halaman. Tanpa warna atau ukuran baru di luar `tokens.json`.
- Komponen layout bersama `core/widgets/` (`DdkPage` batas lebar dan gutter, `DdkSectionHeader`, `DdkStatCard`, `DdkActionTile`, `DdkStatusPill`, `DdkEmptyState`) di kedua app.
- Penjual: Beranda baru (sapaan, status toko, dua angka hari ini, satu kartu aksi untuk pesanan baru, pintasan 2 kolom) dan navigasi bawah 5 tab (Beranda, Pesanan, Produk, Toko, Akun) lewat `ShellRoute`.
- Pembeli: Beranda dirapikan (lokasi, pencarian satu baris, chip radius dan mode, kartu toko) dan navigasi bawah 4 tab (Beranda, Pesanan, Keranjang, Profil); Keluar pindah ke Profil.
- Semua layar: tata letak responsif (konten dibatasi lebar, tanpa overflow pada 320 px dan skala teks 1,3), tanpa kunci orientasi.
- Mockup `design-system/daridanke/mockups.html`: figur Beranda penjual dan Beranda pembeli baru.

## Non-goals
- Mengubah perilaku, API, rute yang sudah ada, atau alur bisnis; semua `Semantics(identifier:)` yang dipakai Maestro dan tes tetap.
- Menambah package, font, atau warna baru; tema gelap penjual (belum ada di v1) [DERIVED: tetap light-first].
- Mendesain ulang web `/seller` dan `/admin`.

## Impact
- Pages per role: BUYER: seluruh layar (tema) dan Beranda, Profil, kerangka navigasi; SELLER: seluruh layar (tema) dan Beranda, kerangka navigasi.
- APIs / events / data: tidak ada perubahan; Beranda penjual memakai `GET /seller/dashboard` yang sudah ada (gagal tidak memblokir layar).
- Modules called: seller-landing-dashboard, order-lifecycle-handover, discovery-radius, buyer-profile-reviews-privacy.
- Platforms: android; screens per role: BUYER semua, SELLER semua.
- E2E scenarios: tes widget Dart (tata letak, skala teks, ukuran layar) dan Maestro android (alur utama lewat navigasi baru).

## Risks
- Navigasi bawah mengubah pola Back: tab akar memakai `go`, bukan `push`; diuji agar Back dari tab kembali ke Beranda lalu keluar (tidak menahan pengguna).
- Pengubahan tema global dapat menggeser tata letak layar lama: dicegah dengan suite tes yang ada ditambah uji ukuran kecil.
