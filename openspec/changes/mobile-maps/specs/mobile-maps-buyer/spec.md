## ADDED Requirements

### Requirement: Mode peta pada pencarian toko dan produk
Sistem SHALL menyediakan toggle Daftar | Peta pada Beranda pembeli yang menampilkan titik pembeli, lingkaran radius terpilih, dan pin toko; mengetuk pin SHALL membuka kartu toko (nama, jarak, buka/tutup, rating, ongkir, minimal pesanan) yang menuju detail toko.
**FRD**: BUY-DISC-01 (celah AC peta: frd-review A105)

#### Scenario: Pembeli beralih ke peta dan membuka toko
- **WHEN** pembeli di Beranda mengetuk "Peta" lalu mengetuk pin sebuah toko
- **THEN** peta menampilkan titik pembeli, lingkaran radius, dan pin toko dalam radius, kartu toko tampil, dan mengetuknya membuka detail toko
- **E2E**: mobile-maps-C01 (maestro; android)

### Requirement: Peta mengikuti hasil dan padanan teks
Sistem SHALL memakai hasil discovery yang sama dengan daftar (radius, filter, kata kunci toko atau produk; pencarian produk memetakan toko pemilik produk) dan SHALL menyediakan daftar teks yang mengikuti filter yang sama sebagai padanan aksesibel peta.
**FRD**: BUY-DISC-03 (celah AC peta: frd-review A105)

#### Scenario: Pencarian produk menampilkan pin toko pemilik
- **WHEN** pembeli mencari "tomat" lalu beralih ke Peta
- **THEN** hanya toko yang menjual produk cocok dan berada dalam radius efektif memiliki pin
- **E2E**: mobile-maps-C02 (maestro; android)

#### Scenario: Radius diubah, pin mengikuti
- **WHEN** pembeli mengganti chip radius dari 3 km ke 1 km pada mode Peta
- **THEN** lingkaran mengecil dan pin toko di luar 1 km hilang bersama kartunya di daftar
- **E2E**: mobile-maps-C03 (maestro; android)

#### Scenario: Tidak ada toko di radius
- **WHEN** tidak ada toko ACTIVE dalam radius
- **THEN** peta tetap tampil dengan titik pembeli dan pesan "Belum ada toko di radius ini"
- **E2E**: mobile-maps-E01 (maestro; android)

#### Scenario: Tile peta gagal dimuat
- **WHEN** perangkat offline atau sumber tile gagal
- **THEN** pesan "Peta tidak dapat dimuat" dan tombol "Lihat daftar" tampil, daftar toko tetap bekerja, tanpa crash
- **E2E**: mobile-maps-E02 (flutter widget test; android) [tile gagal tidak dapat dipaksa deterministik di emulator: sumber tile publik]

#### Scenario: Pin tidak hanya dibedakan oleh warna
- **WHEN** toko buka dan toko tutup tampil bersamaan
- **THEN** pin toko tutup memakai bentuk kosong dan label "Tutup", pin buka bentuk penuh dan label "Buka"
- **E2E**: mobile-maps-C04 (flutter widget test; android)

### Requirement: Koordinat toko di API pembeli dibulatkan
Sistem SHALL mengirim `map_point` yang dibulatkan ke kisi `store_map_precision_m` (default 100 m, dari `system_settings`) pada kartu toko discovery dan SHALL TIDAK pernah mengirim koordinat persis toko ke pembeli; jarak dan kelayakan radius tetap dihitung server dari titik asli, dan hanya toko ACTIVE dalam radius efektif yang dikembalikan.
**FRD**: BUY-DISC-01, SEC-25/27 (privasi lokasi)

#### Scenario: Respons tidak memuat titik persis
- **WHEN** pembeli memanggil discovery di dekat toko berkoordinat persis diketahui
- **THEN** `map_point` berbeda dari koordinat asli, berada dalam setengah diagonal sel kisi darinya, dan tidak ada field koordinat lain di respons
- **E2E**: mobile-maps-C05 (playwright; api)

#### Scenario: Titik sama untuk permintaan berulang
- **WHEN** discovery dipanggil dua kali dari titik pembeli berbeda
- **THEN** `map_point` toko identik (tidak ada jitter acak yang dapat dirata-ratakan)
- **E2E**: mobile-maps-N01 (playwright; api)

#### Scenario: Toko non-ACTIVE atau di luar radius tidak muncul
- **WHEN** ada toko SUSPENDED dan toko di luar radius efektif
- **THEN** keduanya tidak ada di respons maupun peta
- **E2E**: mobile-maps-N02 (playwright; api)

### Requirement: Pin alamat dan peta titik antar pembeli
Sistem SHALL menyediakan pemilih pin pada alamat antar saat checkout (GPS sekarang atau geser pin; selisih GPS dan alamat lebih dari `address_gps_mismatch_m` meminta konfirmasi) dan peta titik antar pada detail pesanan sejak ACCEPTED; PIN serah-terima SHALL TIDAK pernah ditampilkan pada peta.
**FRD**: BUY-CHK-01, BUY-ORD-03

#### Scenario: Pin alamat dikonfirmasi saat selisih besar
- **WHEN** pembeli menyimpan alamat dengan pin yang digeser lebih dari `address_gps_mismatch_m` dari GPS saat ini
- **THEN** form alamat memuat pemilih pin (`address_map_picker`) dan server menandai `address_gps_mismatch`, sehingga kotak konfirmasi pin (`chk_pin_map`) wajib dicentang sebelum memesan
- **E2E**: mobile-maps-C06 (flutter widget test; android) [pemilih pin: cart_checkout_test; konfirmasi selisih: `mismatchOnce` yang sudah ada]

#### Scenario: Peta titik antar tanpa PIN
- **WHEN** pembeli membuka pesanan berstatus OUT_FOR_DELIVERY
- **THEN** `order_map` menampilkan titik antar dan teks PIN tidak muncul di dalam peta
- **E2E**: mobile-maps-C07 (maestro; android)
