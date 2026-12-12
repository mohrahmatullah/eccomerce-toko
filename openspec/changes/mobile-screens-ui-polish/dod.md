# DoD mobile-screens-ui-polish (2026-12-12)

## Status: selesai untuk cakupan change (tahap 1-4)
- Akar masalah alur toko: produk di halaman toko memakai `onTap: () {}` (tidak membuka detail), ulasan gagal menjatuhkan seluruh halaman, tanpa keadaan kosong atau coba lagi. Diperbaiki; rute dan API tidak berubah.
- Selesai: halaman toko, detail produk, keranjang pembeli; komponen bersama `DdkErrorState`, `DdkLoadingList`, `DdkNotice` di kedua app (seller hanya menerima komponen, belum dipakai).
- Cakupan bukti sengaja terbatas pada yang disentuh: store_page_test (9), discovery_test, test/features/cart, analyze file terkait, Maestro C01 2x. Suite penuh dan regresi Maestro luas tidak dijalankan.
- Perubahan perilaku: tombol Tambah ke keranjang di detail produk nonaktif bila toko tutup (server tetap penentu).
- Tahap 2: mockups.html (S1-S3), checkout, status pesanan, detail pesanan, PIN serah-terima, daftar dan detail sengketa pembeli dirapikan; `buyer_screens_polish_test` (6) lulus dan menemukan overflow nyata di status pesanan (diperbaiki). Maestro lama yang menyentuh layar ini dijalankan (checkout C01 C02, orders, disputes C02 C03 N06 E07) dan lulus setelah flow checkout C02 dan disputes C02 dan N06 disesuaikan: keyboard (hideKeyboard sudah dihapus sebelumnya) menutup tombol Simpan alamat dan Kirim komplain, jadi flow memakai `pressKey: Enter` atau `scrollUntilVisible`.
- Tangkapan layar emulator layar tahap 2 belum diperiksa; hanya mockup dan tes widget.
- Tahap 3 (penjual): notifikasi, strike, dashboard, detail pesanan, serah-terima, daftar dan detail sengketa, sesi aktif dirapikan; mockup S4-S7; `screens_polish_test` (10 tes) lulus dan menemukan overflow nyata di kartu notifikasi pada 320x568 (diperbaiki). Aksi utama pesanan dan Verifikasi PIN kini oranye; galat aksi pesanan kini tampil sebagai pita (sebelumnya tidak tampil bila detail sudah termuat).
- Maestro lama yang menyentuh layar ini dijalankan dan lulus (orders, fraud C06 dan C06E, workspace C07, disputes). Flow fraud C06-empty disesuaikan ke regex `.*Belum ada strike.*` karena Semantics container menggabungkan judul dan pesan keadaan kosong.
- Tangkapan layar emulator layar tahap 2 dan 3 belum diperiksa; bukti berupa mockup, tes widget, dan flow Maestro.
- Tahap 4: ulasan, profil, bantuan, form komplain, sheet filter, tampilan peta (pembeli); Toko saya dan wizard pendaftaran toko (penjual) dirapikan; mockup S8-S11. `rest_screens_polish_test` (6) dan `screens_polish_test` (12) lulus; keduanya menemukan overflow nyata (sheet filter pada 320x568) yang diperbaiki.
- Maestro lama dijalankan dan lulus (buyer-profile 8/8, reviews, disputes, maps, store-onboarding-kyc C02). Flow maps C08 dan C09 disesuaikan (swipe di area non-peta sebelum menekan Ajukan lokasi baru) karena kartu Toko saya kini lebih tinggi.
- Tangkapan layar emulator layar tahap 2-4 belum diperiksa; bukti berupa mockup, tes widget, dan flow Maestro.
- Catatan: layar yang sudah memakai kerangka baru dari mobile-auth-ui-polish (daftar produk, form produk) tidak diubah lagi di change ini. Suite penuh tidak dijalankan sengaja; verifikasi penuh sebelum merge ke main lewat CI.
