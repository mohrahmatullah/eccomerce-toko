## ADDED Requirements

### Requirement: Kerangka navigasi penjual
Sistem SHALL menampilkan halaman penjual setelah masuk di dalam satu kerangka: di bawah 768 px bilah bawah lima tab (Beranda, Pesanan, Produk, Toko, Akun) dengan label selalu tampil, dan Sengketa, Strike, Sesi perangkat dijangkau dari Akun serta Notifikasi dari ikon lonceng; mulai 768 px sidebar memuat semua tujuan. Tab aktif memakai `aria-current="page"` dan URL tidak berubah.
**FRD**: SEL-DASH-01, SEL-AUTH-03

#### Scenario: Ponsel memakai bilah bawah
- **WHEN** penjual aktif membuka /seller/dashboard pada 360x640
- **THEN** bilah bawah lima tab tampil, Beranda bertanda aktif, dan Akun membuka daftar Sengketa, Strike, Sesi perangkat
- **E2E**: web-ui-polish-C01 (playwright; web)

### Requirement: Dasbor penjual berkartu
Sistem SHALL menampilkan dasbor dengan judul halaman, pemilih periode (Hari ini, 7 hari, 30 hari), peringatan sebagai pita berikon, lima kartu metrik berangka tabular, dan blok Perlu tindakan berisi pesanan menunggu dengan hitung mundur dan satu aksi oranye menuju daftar pesanan masuk. Status toko selain aktif menampilkan pita penjelasan, bukan metrik.
**FRD**: SEL-DASH-01

#### Scenario: Dasbor desktop
- **WHEN** penjual dengan toko aktif membuka /seller/dashboard pada 1280x720 lalu memilih 7 hari
- **THEN** sidebar, lima metrik, dan blok Perlu tindakan tampil, dan metrik dimuat ulang untuk periode itu
- **E2E**: web-ui-polish-C02 (playwright; web)

### Requirement: Pesanan penjual rapi di semua lebar
Sistem SHALL menampilkan daftar pesanan sebagai kartu (kode, pembeli samaran, ringkasan item, total tunai rata kanan, status titik + teks, hitung mundur untuk pesanan menunggu) dengan tab status; Terima di daftar berwarna hijau dan hanya di detail berwarna oranye; detail menampilkan bilah aksi lengket Tolak dan Terima tanpa menggulir; telepon dan alamat pembeli tetap tersamar sebelum diterima.
**FRD**: SEL-ORD-01, SEL-ORD-02

#### Scenario: Detail pesanan di ponsel
- **WHEN** penjual membuka detail pesanan menunggu pada 360x640
- **THEN** bilah aksi Tolak dan Terima terlihat tanpa menggulir dan alamat pembeli tidak tampil
- **E2E**: web-ui-polish-C03 (playwright; web)

### Requirement: Produk penjual responsif
Sistem SHALL menampilkan daftar produk sebagai kartu grid 1, 2, dan 3 kolom (nama, harga tabular, stok inline, status titik + teks; aksi stok dan pilihan massal tetap di kartu), dengan Tambah produk sebagai satu-satunya aksi oranye; form produk tersusun dalam kartu per bagian, galat di bawah kolom yang salah, fokus pindah ke kolom salah pertama saat kirim, dan bilah simpan lengket.
**FRD**: SEL-PRD-01, SEL-PRD-02

#### Scenario: Form produk dengan galat
- **WHEN** penjual mengosongkan harga lalu menekan Simpan produk pada 360x640
- **THEN** galat tampil di bawah kolom Harga, fokus berada di kolom itu, dan tidak ada permintaan yang dikirim
- **E2E**: web-ui-polish-C04 (playwright; web)

### Requirement: Toko, notifikasi, sengketa, dan akun berkartu
Sistem SHALL menampilkan Toko saya dengan status titik + teks, pita persetujuan lokasi, tombol buka atau tutup, pengaturan pengantaran, dan peta; Notifikasi dan Sengketa sebagai kartu dengan status titik + teks (Baru, Menunggu tanggapan); dan Akun sebagai daftar tujuan dengan Keluar bergaya bahaya. Semua tanpa scroll horizontal.
**FRD**: SEL-STO-02, SEL-STO-04, SEL-NTF-01, SEL-DSP-01

#### Scenario: Notifikasi dan sengketa
- **WHEN** penjual membuka Notifikasi lalu Sengketa pada 360x640 dan 1280x720
- **THEN** setiap item tampil sebagai kartu dengan status titik + teks dan halaman tidak menggulir mendatar
- **E2E**: web-ui-polish-C06 (playwright; web)

#### Scenario: Toko saya
- **WHEN** penjual dengan perubahan lokasi menunggu membuka Toko saya
- **THEN** pita persetujuan lokasi tampil dan tombol Tutup toko mengubah status menjadi tutup
- **E2E**: web-ui-polish-C05 (playwright; web)

### Requirement: Aksesibilitas web penjual
Sistem SHALL menyediakan tautan "Lewati ke konten" sebagai fokus pertama, `lang="id"`, cincin fokus terlihat pada semua tautan dan kontrol, urutan Tab sesuai urutan visual, target sentuh minimal 44 px untuk navigasi dan tombol, kontras teks minimal 4,5:1, status yang tidak bergantung warna, dan nol pelanggaran axe berat serius atau kritis pada halaman penjual.
**FRD**: NFR-07, NFR-06

#### Scenario: Papan ketik dan axe
- **WHEN** halaman dasbor, pesanan, produk, dan toko dibuka lalu Tab ditekan dari awal
- **THEN** fokus pertama pada Lewati ke konten, setiap fokus terlihat, dan axe tidak melaporkan pelanggaran serius atau kritis
- **E2E**: web-ui-polish-C07 (playwright; web)

### Requirement: Keadaan memuat, kosong, dan galat penjual
Sistem SHALL menampilkan kerangka (skeleton) yang menjaga tinggi saat memuat dengan `aria-busy` dan teks "Memuat…" ber-`role="status"`, keadaan kosong berisi ikon, judul, dan saran, dan galat sebagai pita `role="alert"` berisi pesan server apa adanya beserta tombol Coba lagi yang memuat ulang tanpa menghapus data yang sudah tampil.
**FRD**: SEL-ORD-01, SEL-PRD-02

#### Scenario: Memuat dan kosong
- **WHEN** daftar pesanan dimuat lambat lalu mengembalikan nol baris
- **THEN** kerangka tampil lebih dulu, lalu keadaan kosong dengan saran tampil
- **E2E**: web-ui-polish-N01 (playwright; web)

#### Scenario: Galat dan coba lagi
- **WHEN** pemuatan daftar pesanan gagal dengan galat server lalu Coba lagi ditekan dan server pulih
- **THEN** pita galat menampilkan pesan server, dan setelah Coba lagi daftar tampil dan pita hilang
- **E2E**: web-ui-polish-E01 (playwright; web)

### Requirement: Responsif tanpa scroll horizontal penjual
Sistem SHALL menampilkan dasbor, pesanan, produk, dan Toko saya pada lebar 360, 768, dan 1280 px tanpa scroll horizontal halaman (lebar dokumen tidak melebihi lebar jendela), memakai grid 1, 2, dan 3 kolom untuk kartu serta menjaga satu aksi oranye per layar.
**FRD**: NFR-06

#### Scenario: Tiga lebar
- **WHEN** dasbor, pesanan, produk, dan Toko saya dibuka pada 360x640, 768x1024, dan 1280x720
- **THEN** `document.documentElement.scrollWidth` tidak melebihi `innerWidth` pada semuanya
- **E2E**: web-ui-polish-M01 (playwright; web)
