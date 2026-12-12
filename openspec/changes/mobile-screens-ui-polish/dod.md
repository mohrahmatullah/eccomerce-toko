# DoD mobile-screens-ui-polish (2026-12-12)

## Status: sebagian (tahap 1 dan 2 selesai, sisa terbuka)
- Akar masalah alur toko: produk di halaman toko memakai `onTap: () {}` (tidak membuka detail), ulasan gagal menjatuhkan seluruh halaman, tanpa keadaan kosong atau coba lagi. Diperbaiki; rute dan API tidak berubah.
- Selesai: halaman toko, detail produk, keranjang pembeli; komponen bersama `DdkErrorState`, `DdkLoadingList`, `DdkNotice` di kedua app (seller hanya menerima komponen, belum dipakai).
- Cakupan bukti sengaja terbatas pada yang disentuh: store_page_test (9), discovery_test, test/features/cart, analyze file terkait, Maestro C01 2x. Suite penuh dan regresi Maestro luas tidak dijalankan.
- Perubahan perilaku: tombol Tambah ke keranjang di detail produk nonaktif bila toko tutup (server tetap penentu).
- Tahap 2: mockups.html (S1-S3), checkout, status pesanan, detail pesanan, PIN serah-terima, daftar dan detail sengketa pembeli dirapikan; `buyer_screens_polish_test` (6) lulus dan menemukan overflow nyata di status pesanan (diperbaiki). Maestro lama yang menyentuh layar ini dijalankan (checkout C01 C02, orders, disputes C02 C03 N06 E07) dan lulus setelah flow checkout C02 dan disputes C02 dan N06 disesuaikan: keyboard (hideKeyboard sudah dihapus sebelumnya) menutup tombol Simpan alamat dan Kirim komplain, jadi flow memakai `pressKey: Enter` atau `scrollUntilVisible`.
- Tangkapan layar emulator layar tahap 2 belum diperiksa; hanya mockup dan tes widget.
- Terbuka: form sengketa, ulasan, bantuan, profil, filter, peta (pembeli) dan semua layar penjual (tasks 3.1-3.2).
