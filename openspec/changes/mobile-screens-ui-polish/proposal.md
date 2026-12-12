## Why
Di Beranda pembeli, kartu toko diketuk membuka halaman toko, tetapi halaman itu sangat polos: status "Buka" berupa teks biasa, produk-produknya tampil sebagai baris yang tidak bisa diketuk (`onTap: () {}`, jadi tidak membuka detail produk), tidak ada keadaan kosong atau galat dengan coba lagi, dan kegagalan memuat ulasan menggagalkan seluruh halaman. Detail produk dan keranjang juga masih memakai ListTile polos. Pemilik meminta alur toko-ke-produk dibenahi dan semua layar lain dirapikan (2026-12-12). FRD: BUY-DISC-04 (detail toko dan produk), BUY-CART-01.

## What Changes
- Halaman toko pembeli: kartu header (nama, status titik + teks, jarak, radius layanan, rating, ongkir, min order, deskripsi), daftar produk yang dapat diketuk menuju `/products/:id`, keadaan kosong, galat dengan tombol Coba lagi, kerangka memuat, pita toko tutup; ulasan gagal dimuat tidak lagi menghalangi halaman.
- Detail produk: kartu nama + harga, nama toko, petunjuk stok, deskripsi, tombol Tambah ke keranjang tetap di bawah (aksi oranye tunggal); nonaktif bila produk tidak tersedia atau toko tutup, dengan alasan tertulis.
- Keranjang: kartu per baris, bilah subtotal + Checkout tetap di bawah, pita galat bila ada produk tidak tersedia.
- Komponen bersama kedua app: `DdkErrorState`, `DdkLoadingList`, `DdkNotice`.
- Mockup `design-system/daridanke/mockups.html`: figur halaman toko (normal, kosong, galat, tutup), detail produk, keranjang.

## Non-goals
- Kontrak API, logika bisnis, harga (server tetap menghitung), aturan keranjang satu toko.
- Layar penjual dan layar pembeli lain (checkout, pesanan, sengketa, ulasan, bantuan, profil) belum dirapikan di change ini; dicatat di dod.md sebagai sisa.

## Impact
- Pages per role: BUYER: halaman toko, detail produk, keranjang.
- APIs / events / data: tidak ada perubahan; memakai `GET /buyer/stores/{id}`, `/buyer/stores/{id}/products`, `/buyer/products/{id}`.
- Modules called: discovery-radius, cart-checkout, mobile-ui-polish.
- Platforms: android; E2E: tes widget Dart dan Maestro android.

## Risks
- Detail produk kini menonaktifkan tombol bila toko tutup (`store.is_open` pada respons produk); bila server tidak mengirim kolom itu, default dianggap buka sehingga perilaku lama tidak berubah.
