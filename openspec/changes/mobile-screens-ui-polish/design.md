## Context
Halaman toko sudah punya rute `/stores/:id` dan Beranda sudah memanggilnya dengan `extra: Spot`. Akar masalah: produk di halaman toko memakai `ProductCardTile(onTap: () {})`, ulasan yang gagal membuang seluruh halaman ke galat, dan tidak ada keadaan kosong atau coba lagi.

## Decisions
- Tidak ada perubahan rute atau API; `onTap` produk memanggil `context.push('/products/:id', extra: spot)`.
- Ulasan dimuat dengan try/catch sendiri (pelengkap); toko atau produk gagal menampilkan `DdkErrorState` dengan Coba lagi.
- Tombol Tambah ke keranjang di detail produk nonaktif bila `isAvailable == false` atau toko tutup; server tetap penentu akhir saat checkout.
- Komponen galat/memuat/pita dibuat sekali di `ddk_layout.dart` dan dipakai kedua app.

## Open questions
- Tidak ada.
