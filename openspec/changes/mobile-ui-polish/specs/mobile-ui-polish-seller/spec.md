## ADDED Requirements

### Requirement: Beranda penjual yang informatif
Sistem SHALL menampilkan pada Beranda penjual sapaan dengan nama, nama toko, status toko (titik + teks Buka/Tutup), jumlah pesanan dan tunai masuk hari ini, dan pintasan ke Produk, Toko, Dashboard, Notifikasi, Sengketa, Strike, dan Sesi aktif; daftar tombol teks lama SHALL tidak dipakai, dan setiap kontrol lama mempertahankan identifier-nya.
**FRD**: SEL-ORD-01, SEL-STO-01

#### Scenario: Beranda terisi
- **WHEN** penjual login dan dashboard hari ini memuat 12 pesanan dan tunai Rp348.000
- **THEN** sapaan, nama toko, status toko, dua angka tersebut, dan pintasan tampil tanpa menggulir pada layar 360x800
- **E2E**: mobile-ui-polish-C01 (maestro; android)

#### Scenario: Ringkasan gagal dimuat
- **WHEN** dashboard gagal dimuat saat Beranda dibuka
- **THEN** angka tampil "-" dengan pesan "Ringkasan belum dapat dimuat." dan tombol coba lagi, dan semua pintasan tetap dapat dipakai
- **E2E**: mobile-ui-polish-E01 (flutter widget test; android)

### Requirement: Satu aksi utama untuk pesanan baru
Sistem SHALL menampilkan kartu aksi oranye "pesanan baru" pada Beranda penjual hanya saat ada pesanan PENDING_SELLER, memuat jumlah dan sisa waktu terpendek, dan SHALL tidak menampilkan warna aksi lain pada layar yang sama.
**FRD**: SEL-ORD-01

#### Scenario: Ada pesanan baru
- **WHEN** ada 2 pesanan PENDING_SELLER
- **THEN** kartu menampilkan "2 pesanan baru" dan tombol "Lihat pesanan" membuka daftar pesanan
- **E2E**: mobile-ui-polish-C03 (maestro; android)

#### Scenario: Tidak ada pesanan baru
- **WHEN** tidak ada pesanan PENDING_SELLER
- **THEN** kartu aksi tidak tampil
- **E2E**: mobile-ui-polish-N01 (flutter widget test; android)

### Requirement: Navigasi bawah penjual
Sistem SHALL menyediakan navigasi bawah dengan tab Beranda, Pesanan, Produk, Toko, dan Akun pada layar akar penjual, dengan label selalu tampil, tab aktif ditandai bentuk dan warna, dan tombol Kembali sistem dari tab non-Beranda SHALL kembali ke Beranda.
**FRD**: SEL-ORD-01

#### Scenario: Pindah tab
- **WHEN** penjual mengetuk tab Pesanan lalu Produk lalu Toko
- **THEN** setiap layar tampil dengan tab aktif sesuai dan navigasi bawah tetap terlihat
- **E2E**: mobile-ui-polish-C04 (maestro; android)

#### Scenario: Kembali dari tab
- **WHEN** penjual di tab Toko menekan Kembali sistem
- **THEN** Beranda tampil dan aplikasi tidak tertutup
- **E2E**: mobile-ui-polish-C05 (flutter widget test; android)

### Requirement: Tata letak responsif dan terbaca
Sistem SHALL memuat seluruh layar penjual tanpa overflow pada lebar 320 px, skala teks 1,3, dan layar tablet 800x1280, dengan konten dibatasi lebar maksimum 640 dan dipusatkan, tanpa mengunci orientasi.
**FRD**: SEL-ORD-01

#### Scenario: Layar kecil dan teks besar
- **WHEN** layar utama penjual dirender pada 320x568 dengan skala teks 1,3
- **THEN** tidak ada galat tata letak dan semua tombol tetap dapat dijangkau
- **E2E**: mobile-ui-polish-C06 (flutter widget test; android)
