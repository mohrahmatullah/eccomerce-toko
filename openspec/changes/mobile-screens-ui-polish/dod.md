# DoD mobile-screens-ui-polish (2026-12-12)

## Status: sebagian (tahap 1 selesai, sisa terbuka)
- Akar masalah alur toko: produk di halaman toko memakai `onTap: () {}` (tidak membuka detail), ulasan gagal menjatuhkan seluruh halaman, tanpa keadaan kosong atau coba lagi. Diperbaiki; rute dan API tidak berubah.
- Selesai: halaman toko, detail produk, keranjang pembeli; komponen bersama `DdkErrorState`, `DdkLoadingList`, `DdkNotice` di kedua app (seller hanya menerima komponen, belum dipakai).
- Cakupan bukti sengaja terbatas pada yang disentuh: store_page_test (9), discovery_test, test/features/cart, analyze file terkait, Maestro C01 2x. Suite penuh dan regresi Maestro luas tidak dijalankan.
- Perubahan perilaku: tombol Tambah ke keranjang di detail produk nonaktif bila toko tutup (server tetap penentu).
- Terbuka: mockups.html belum diperbarui; layar pembeli lain dan semua layar penjual belum dirapikan (tasks 2.1-2.3).
