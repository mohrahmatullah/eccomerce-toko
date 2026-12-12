## Gate 0 decisions
Keputusan pemilik 2026-12-12: perbaiki Beranda penjual dan seluruh tata letak kedua APK, pakai skill ui-ux-pro-max, flutter-build-responsive-layout, flutter-fix-layout-issues, buat OpenSpec dan perbaiki mockup HTML. Keputusan turunan (default wajar, dapat dikoreksi pemilik): navigasi bawah (penjual 5 tab, pembeli 4 tab), tanpa package baru, tema light-first.

### Actors and role matrix
| Role | Action | Grant/Refuse |
|---|---|---|
| SELLER | Melihat Beranda, tab navigasi | Grant (sesi aktif; rute publik tetap tanpa navigasi bawah) |
| BUYER | Melihat Beranda, tab navigasi | Grant |
| Anonim | Layar login/landing | Tanpa navigasi bawah; tampilan memakai tema baru |

### Data model
Tidak ada. Data Beranda penjual: `GET /seller/dashboard?period=today` (sudah ada). Kegagalan atau galat jaringan menampilkan pesan ringkas dan pintasan tetap dapat dipakai.

### API / contract table
Tidak ada route baru dan tidak ada perubahan kontrak.

### Errors
| Status | Code | Message | Rule |
|---|---|---|---|
| (klien) | - | "Ringkasan belum dapat dimuat." | dashboard gagal dimuat; angka diganti "-" dan tombol coba lagi |

### Arsitektur UI
- `core/theme/app_theme.dart`: `ThemeData` lengkap dari `AppTokens` (tanpa hex baru): `appBarTheme` (latar surface, tanpa bayangan saat diam, judul 18/600), `cardTheme` (elevasi 2, radius 12, tanpa garis), `inputDecorationTheme` (terisi, radius 12, fokus hijau, galat merah), `filledButtonTheme`/`outlinedButtonTheme`/`textButtonTheme` (tinggi 48, radius 12), `chipTheme` (pil), `navigationBarTheme` (indikator hijau lembut, label selalu tampil), `listTileTheme`, `snackBarTheme`, `dividerTheme`, `pageTransitionsTheme` (Android: fade-through, hormati reduce-motion).
- `core/widgets/ddk_layout.dart`: `DdkPage` (`LayoutBuilder` + `ConstrainedBox(maxWidth: 640)` terpusat, gutter 16), `DdkSectionHeader`, `DdkStatCard`, `DdkActionTile` (ikon + label + subjudul, `Semantics(identifier:)`, minimal 48 px), `DdkStatusPill` (titik + teks), `DdkEmptyState`.
- Penjual: `ShellRoute` dengan `NavigationBar` untuk `/`, `/orders`, `/products`, `/store`, dan `/account`; subhalaman (`/orders/:id`, `/products/new`, dst.) berada di luar shell agar bilah tidak menutupi form. `HomePage` memakai `DdkStatCard`/`DdkActionTile`; semua id lama (`seller_open_*_button`, `auth_logout_button`, `auth_go_sessions_button`) tetap ada.
- Pembeli: `ShellRoute` dalam shell GPS yang ada untuk `/`, `/orders`, `/cart`, `/profile`; id lama dipertahankan (`home_orders_button`, `home_cart_button`, `home_profile_button`, `auth_logout_button` pindah ke Profil).
- Tata letak responsif (skill flutter-build-responsive-layout): keputusan dari `LayoutBuilder`/`MediaQuery.sizeOf`, tanpa cek perangkat, tanpa kunci orientasi; daftar memakai `ListView.builder`. Perbaikan overflow (skill flutter-fix-layout-issues): `Expanded`/`Flexible` pada `Row` berisi teks, `SingleChildScrollView` untuk form pada layar pendek.
- Aksesibilitas: sasaran sentuh 48, label pada ikon, status dengan titik + teks, kontras diaudit (`app_theme_contrast_test.dart`), skala teks 1,3 tanpa overflow.

### Test plan
Widget test per komponen dan per layar utama pada 320x568, 360x800 dan 800x1280 dengan `textScaler` 1,3 (tanpa `RenderFlex overflowed`); tes Beranda penjual (data, kosong, galat); tes navigasi bawah (tab, Back); Maestro: login penjual lalu tab Pesanan, Produk, Toko; login pembeli lalu tab Pesanan, Profil lalu Keluar; seluruh flow Maestro lama dijalankan ulang sebagai regresi.
