## Gate 0 decisions
Keputusan pemilik 2026-12-12: perbaiki tampilan login dan register seller dan buyer, seluruh tata letak kedua APK, pakai skill ui-ux-pro-max, flutter-build-responsive-layout, flutter-fix-layout-issues, buat OpenSpec dan perbaiki mockup HTML. Keputusan turunan (default wajar, dapat dikoreksi pemilik): registrasi penjual di APK dibagi dua tahap (akun lalu wizard toko yang sudah ada) [DERIVED: FRD SEL-AUTH-01 menyebut wizard 4 langkah; langkah 1-2 dilayani layar baru, langkah 3-4 tetap `OnboardingPage`], logo digambar dengan `CustomPaint` (tanpa aset atau package baru), tombol lihat password tersedia di semua kolom password.

### Actors and role matrix
| Role | Action | Grant/Refuse |
|---|---|---|
| Anonim | Melihat landing, login, register, OTP, lupa password | Grant (rute publik) |
| Anonim | Membuka `/register/otp` tanpa draf | Refuse: diarahkan ke `/register` |
| SELLER/BUYER login | Membuka rute publik | Refuse: diarahkan ke beranda (guard yang ada) |

### Data model
Tidak ada perubahan skema. `RegisterDraft` (nama, nomor, password, detik kirim ulang) hanya di memori; penjual memakai tipe yang sama dengan pembeli.

### API / contract table
| Method | Path | Auth | Catatan |
|---|---|---|---|
| POST | `/auth/seller/otp/request` | - | body `{phone, purpose: REGISTER}`; sudah ada |
| POST | `/auth/seller/register` | - | body `RegisterBody`; sudah ada; sesi disimpan seperti login |

Tidak ada route baru dan tidak ada perubahan `openapi.json`.

### Errors
Galat server ditampilkan apa adanya (pesan id-ID, kode stabil di balik). Galat klien: validasi kolom (nama 2-60, nomor `^(\+62|62|0)8[0-9]{8,12}$`, password 8-128, ToS wajib) mencerminkan server; server tetap penentu akhir.

### Arsitektur UI
- `features/auth/presentation/widgets/auth_widgets.dart` (kedua app, isi sama): `AuthShell`, `AuthScaffold` (dalam-app, gaya dirapikan), `AuthTextField` (stateful hanya untuk tombol lihat password; id tombol `<id>_toggle`), `AuthErrorBanner`, `AuthOtpField`, `AuthStepBadge`, `AuthPrimaryButton`, `AuthLinkButton`. `core/widgets/ddk_logo.dart`: `DdkLogoMark`.
- Penjual: `landing_page.dart` dirombak; `register_page.dart` dan `register_otp_page.dart` baru; `auth_repository` mendapat `requestRegisterOtp` dan `register`; rute `/register` dan `/register/otp` publik dengan guard draf.
- Responsif (skill flutter-build-responsive-layout): `LayoutBuilder` + `ConstrainedBox(maxWidth: 640)`, `SingleChildScrollView` dengan `minHeight` viewport agar tombol utama tetap terjangkau saat keyboard muncul; tanpa kunci orientasi. Perbaikan overflow (skill flutter-fix-layout-issues): `Expanded` pada `Row` berteks, `Wrap` untuk baris tombol.
- Aksesibilitas: label terlihat (bukan hanya placeholder), galat dekat kolom dan sebagai `liveRegion`, sasaran sentuh 48, `autofillHints`, kontras AA dari token, skala teks 1,3.

### Test plan
Widget test per layar (pembeli dan penjual): id lengkap, tombol lihat password, validasi kolom, tombol nonaktif sampai valid, galat server, hitung mundur kirim ulang, 320x568 skala 1,3, tablet 800x1280. Maestro: login pembeli dan penjual (lihat password), daftar pembeli, daftar penjual sampai beranda; regresi flow auth lama dan mobile-ui-polish.
