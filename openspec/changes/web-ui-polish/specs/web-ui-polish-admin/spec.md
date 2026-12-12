## ADDED Requirements

### Requirement: Kerangka navigasi admin
Sistem SHALL menampilkan halaman admin dalam kerangka: mulai 1024 px sidebar hijau tua dengan grup Pengaturan, penanda aktif `aria-current="page"`, dan blok pengguna; di bawah 1024 px tombol Buka menu (44 px) membuka laci yang menutup lewat Esc, klik latar, atau memilih menu, lalu mengembalikan fokus ke tombol. Item menu tetap mengikuti sub-peran.
**FRD**: ADM-DASH-01, ADM-USR-01

#### Scenario: Laci di ponsel
- **WHEN** admin SUPPORT_VIEWER membuka /admin/dashboard pada 360x640 lalu menekan Buka menu dan Esc
- **THEN** laci terbuka berisi hanya menu yang diizinkan, Esc menutupnya, dan fokus kembali ke tombol Buka menu
- **E2E**: web-ui-polish-C08 (playwright; web)

### Requirement: Ringkasan admin
Sistem SHALL menampilkan Ringkasan dengan judul, waktu pembaruan, tombol Muat ulang, lima kartu KPI berangka tabular dengan status titik + teks untuk keadaan yang perlu tindakan, daftar Perlu perhatian, dan pesanan terbaru memakai komponen tabel bersama; kartu mengikuti 2, 3, dan 5 kolom pada 360, 768, dan 1280 px.
**FRD**: ADM-DASH-01

#### Scenario: Ringkasan
- **WHEN** admin membuka /admin/dashboard pada 1280x720 lalu menekan Muat ulang
- **THEN** lima KPI dan Perlu perhatian tampil dan waktu pembaruan berubah
- **E2E**: web-ui-polish-C09 (playwright; web)

### Requirement: Satu komponen tabel responsif
Sistem SHALL memakai satu komponen tabel pada pesanan, toko, pembeli, sengketa, flag fraud, ulasan, log WA, dan audit: mulai 768 px tabel dengan header lengket, baris 52 px, angka uang rata kanan, status titik + teks, kolom sisa waktu dengan bilah, urut, pilihan massal, dan paginasi; di bawah 768 px daftar kartu tanpa scroll horizontal.
**FRD**: ADM-ORD-01, ADM-STO-01, ADM-DSP-01, ADM-AUD-01, ADM-USR-01

#### Scenario: Tabel pesanan
- **WHEN** admin membuka /admin/orders pada 1280x720 lalu pada 360x640
- **THEN** pada 1280 tabel berheader lengket dengan total rata kanan, pada 360 daftar kartu, dan halaman tidak menggulir mendatar
- **E2E**: web-ui-polish-C10 (playwright; web)

### Requirement: Detail toko dan pengaturan admin
Sistem SHALL menampilkan detail toko dengan dokumen KYC, data, dan riwayat, serta bilah aksi lengket Tolak dan Setujui yang meminta alasan lewat dialog; dan Pengaturan dikelompokkan per topik dengan kunci pengaturan terlihat, galat di bawah kolom, dan Simpan yang meminta password ulang, tanpa mengubah aturan otorisasi.
**FRD**: ADM-STO-01, ADM-CFG-01

#### Scenario: Keputusan toko
- **WHEN** admin berwenang menekan Tolak pada toko menunggu KYC
- **THEN** dialog meminta alasan, tombol Kirim nonaktif sampai alasan terisi, dan keputusan tercatat
- **E2E**: web-ui-polish-C11 (playwright; web)

#### Scenario: Pengaturan
- **WHEN** admin Super mengubah nilai di luar rentang lalu menyimpan
- **THEN** galat tampil di bawah kolom itu dan tidak ada perubahan tersimpan
- **E2E**: web-ui-polish-C12 (playwright; web)

### Requirement: Aksesibilitas web admin
Sistem SHALL menyediakan tautan Lewati ke konten, dialog berbasis `<dialog>` yang memindahkan fokus ke dalam, menjebaknya, menutup lewat Esc dan mengembalikan fokus ke pemicu, cincin fokus terlihat, target sentuh 44 px (termasuk kotak centang tabel), dan nol pelanggaran axe serius atau kritis pada halaman admin.
**FRD**: NFR-07

#### Scenario: Dialog dan axe
- **WHEN** dialog alasan dibuka dari detail toko lalu Esc ditekan, dan axe dijalankan pada Ringkasan, Pesanan, Toko, dan Pengaturan
- **THEN** fokus kembali ke tombol pemicu dan tidak ada pelanggaran serius atau kritis
- **E2E**: web-ui-polish-C13 (playwright; web)

### Requirement: Keadaan memuat, kosong, dan galat admin
Sistem SHALL menampilkan tabel memuat sebagai baris kerangka dengan tinggi tetap, keadaan kosong dengan saran, dan galat sebagai pita `role="alert"` berisi pesan server beserta Coba lagi yang tidak menghapus baris yang sudah tampil.
**FRD**: ADM-ORD-01, ADM-AUD-01

#### Scenario: Memuat dan kosong
- **WHEN** /admin/orders dimuat lambat lalu mengembalikan nol baris
- **THEN** baris kerangka tampil lebih dulu lalu keadaan kosong dengan saran
- **E2E**: web-ui-polish-N02 (playwright; web)

#### Scenario: Galat dan coba lagi
- **WHEN** pemuatan /admin/orders gagal lalu Coba lagi ditekan setelah server pulih
- **THEN** pita galat tampil dengan pesan server, lalu tabel tampil dan pita hilang
- **E2E**: web-ui-polish-E02 (playwright; web)

### Requirement: Responsif tanpa scroll horizontal admin
Sistem SHALL menampilkan Ringkasan, Pesanan, Toko, Sengketa, Audit log, dan Pengaturan pada 360, 768, dan 1280 px tanpa scroll horizontal halaman, memakai laci di bawah 1024 px dan kartu di bawah 768 px.
**FRD**: NFR-06

#### Scenario: Tiga lebar
- **WHEN** keenam halaman dibuka pada 360x640, 768x1024, dan 1280x720
- **THEN** lebar dokumen tidak melebihi lebar jendela pada semuanya
- **E2E**: web-ui-polish-M02 (playwright; web)
