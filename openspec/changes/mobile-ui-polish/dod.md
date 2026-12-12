# DoD mobile-ui-polish (2026-12-12)

## Gate 0
- Keputusan pemilik dan turunan tercatat di design.md. Open questions: None.

## Status
- Diimplementasikan di `mobile-buyer` dan `mobile-seller` (tema bersama, komponen `core/widgets/ddk_layout.dart`, navigasi bawah, Beranda penjual baru, Beranda pembeli dirapikan). Bukti per tugas ada di tasks.md.
- Flutter: `flutter analyze` bersih; buyer 173 dan seller 142 tes widget lulus (tes baru: `test/features/home/home_test.dart`, `test/features/discovery/ui_polish_test.dart`).
- Maestro (emulator `daridanke_api35`, APK dev baru): `scripts/e2e-ui-polish.sh all` C01 C03 C04 C02 C08 C07 lulus dua putaran; regresi `e2e-maps.sh all` 8/8, `e2e-orders.sh all`, `e2e-buyer-profile.sh all` lulus.
- Perubahan perilaku yang disengaja: Keluar pembeli pindah ke tab Profil; Keluar, Sesi aktif, dan Uji GPS penjual pindah ke tab Akun; pintasan penjual menjadi kartu 2 kolom. Semua identifier lama dipertahankan; flow `gps-integrity-C07` diperbarui (buka tab Akun dulu) dan subflow login tidak lagi memanggil `hideKeyboard` setelah OTP (Back pada layar masuk menutup aplikasi di emulator ini).
- Terbuka: tema gelap penjual (belum ada di v1); layar lanjutan (form produk, onboarding, sengketa, checkout) mewarisi tema baru tetapi belum disusun ulang satu per satu.
