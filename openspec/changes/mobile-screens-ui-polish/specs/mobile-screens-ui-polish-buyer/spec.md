## ADDED Requirements

### Requirement: Kartu toko membuka halaman toko berisi produk
Sistem SHALL membuka halaman toko saat kartu toko di Beranda diketuk, menampilkan header toko dan daftar produk toko, dan membuka detail produk saat sebuah produk diketuk; Back kembali ke layar sebelumnya.
**FRD**: BUY-DISC-04

#### Scenario: Toko ke produk
- **WHEN** pembeli mengetuk kartu toko lalu salah satu produk
- **THEN** halaman toko menampilkan status, ongkir, dan produknya, lalu detail produk tampil
- **E2E**: mobile-screens-ui-polish-C01 (maestro; android)

#### Scenario: Produk diketuk di halaman toko
- **WHEN** pembeli mengetuk produk di halaman toko lalu menekan Back
- **THEN** detail produk tampil lalu halaman toko tampil kembali
- **E2E**: mobile-screens-ui-polish-C02 (flutter widget test; android)

### Requirement: Halaman toko menangani keadaan kosong, galat, dan tutup
Sistem SHALL menampilkan pesan "Toko ini belum punya produk" bila produk kosong, pesan galat dengan tombol Coba lagi bila toko gagal dimuat (pesan server apa adanya), pita "Toko sedang tutup" bila toko tutup dengan produk tetap terlihat, dan tetap menampilkan toko dan produk bila hanya ulasan yang gagal dimuat.
**FRD**: BUY-DISC-04

#### Scenario: Toko tanpa produk
- **WHEN** toko tidak punya produk aktif
- **THEN** keadaan kosong tampil
- **E2E**: mobile-screens-ui-polish-N01 (flutter widget test; android)

#### Scenario: Toko tutup
- **WHEN** toko berstatus tutup
- **THEN** pita tutup tampil dan produk tetap terlihat
- **E2E**: mobile-screens-ui-polish-N02 (flutter widget test; android)

#### Scenario: Galat memuat
- **WHEN** server menolak atau jaringan putus
- **THEN** pesan galat dan Coba lagi tampil, dan Coba lagi memuat ulang
- **E2E**: mobile-screens-ui-polish-E01 (flutter widget test; android)

#### Scenario: Ulasan gagal
- **WHEN** hanya ulasan yang gagal dimuat
- **THEN** toko dan produk tetap tampil
- **E2E**: mobile-screens-ui-polish-E02 (flutter widget test; android)

### Requirement: Detail produk dan keranjang rapi dan responsif
Sistem SHALL menampilkan detail produk dengan tombol Tambah ke keranjang tetap di bawah (nonaktif bila produk tidak tersedia atau toko tutup, disertai alasan) dan keranjang dengan kartu per baris serta bilah subtotal dan Checkout tetap, tanpa overflow pada 320x568 skala teks 1,3 dan tablet 800x1280.
**FRD**: BUY-DISC-04, BUY-CART-01

#### Scenario: Layar kecil dan tablet
- **WHEN** halaman toko dan detail produk dibuka pada 320x568 skala 1,3 dan 800x1280
- **THEN** tidak ada overflow dan tombol Tambah ke keranjang tersedia
- **E2E**: mobile-screens-ui-polish-C03 (flutter widget test; android)

#### Scenario: Pesan server ditampilkan
- **WHEN** server menjawab 404 untuk toko di luar jangkauan
- **THEN** pesan server tampil apa adanya
- **E2E**: mobile-screens-ui-polish-E03 (flutter widget test; android)

### Requirement: Checkout, status pesanan, PIN, dan sengketa pembeli rapi
Sistem SHALL menampilkan checkout dengan ringkasan total pada kartu, catatan COD dan peringatan sebagai pita berikon, galat sebagai pita merah, tombol Pesan oranye tunggal; status pesanan menunggu dengan kartu kode, pil status dan hitung mundur; detail pesanan dengan pil status, linimasa, rincian item; PIN serah-terima pada kartu; serta daftar dan detail sengketa berkartu dengan keadaan kosong, memuat, dan galat, semua tanpa overflow pada 320x568 skala 1,3 dan tablet 800x1280.
**FRD**: BUY-CHK-01, BUY-ORD-01, BUY-DSP-02

#### Scenario: Status pesanan dan sengketa pada layar kecil dan tablet
- **WHEN** status pesanan menunggu serta daftar dan detail sengketa dibuka pada 320x568 skala 1,3 dan 800x1280
- **THEN** tidak ada overflow dan identifier lama tetap ada
- **E2E**: mobile-screens-ui-polish-C04 (flutter widget test; android)

#### Scenario: Daftar sengketa kosong
- **WHEN** pembeli belum punya sengketa
- **THEN** keadaan kosong "Belum ada sengketa" tampil
- **E2E**: mobile-screens-ui-polish-N03 (flutter widget test; android)

#### Scenario: Galat dapat diulang
- **WHEN** sebuah layar gagal dimuat
- **THEN** pesan galat dan tombol Coba lagi tampil, dan Coba lagi memanggil ulang pemuatan
- **E2E**: mobile-screens-ui-polish-E04 (flutter widget test; android)

### Requirement: Ulasan, profil, bantuan, form komplain, dan filter pembeli rapi
Sistem SHALL menampilkan form ulasan (kartu penilaian bintang, tombol Kirim oranye), profil (bagian Akun, Preferensi, Bantuan dan data dalam kartu, galat dan info sebagai pita), pusat bantuan (FAQ dan kontak DPO dalam kartu), form komplain (alasan dalam kartu, galat per kolom, pita offline, Kirim oranye), dan sheet filter (harga berdampingan, dropdown selebar kolom, galat sebagai pita), tanpa overflow pada 320x568 skala 1,3 dan tablet 800x1280.
**FRD**: BUY-RVW-01, BUY-PRF, BUY-DSP-01, BUY-DISC-03

#### Scenario: Ulasan
- **WHEN** form ulasan dibuka pada 320x568 skala 1,3 dan 800x1280
- **THEN** tidak ada overflow dan tombol Kirim ulasan tersedia
- **E2E**: mobile-screens-ui-polish-C10 (flutter widget test; android)

#### Scenario: Profil dan bantuan
- **WHEN** profil dan pusat bantuan dibuka pada 320x568 skala 1,3 dan 800x1280
- **THEN** tidak ada overflow dan identifier lama tetap ada
- **E2E**: mobile-screens-ui-polish-C11 (flutter widget test; android)

#### Scenario: Form komplain dan filter
- **WHEN** form komplain dan sheet filter dibuka pada 320x568 skala 1,3 dan 800x1280
- **THEN** tidak ada overflow dan tombol Terapkan tersedia
- **E2E**: mobile-screens-ui-polish-C12 (flutter widget test; android)
