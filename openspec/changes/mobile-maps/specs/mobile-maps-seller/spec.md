## ADDED Requirements

### Requirement: Pin titik toko dan pratinjau radius
Sistem SHALL menggantikan kolom lat/lng teks dengan pemilih pin di wizard registrasi langkah 3 dan halaman Toko: pin dapat digeser, tombol "Gunakan lokasi saya" memakai GPS (di APK GPS wajib dan lokasi palsu ditolak), dan lingkaran radius mengikuti nilai radius dalam batas `[radius_global_min_m, radius_global_max_m]`; validasi server SHALL tidak berubah.
**FRD**: SEL-AUTH-01, SEL-STO-01

#### Scenario: Penjual menggeser pin dan mengubah radius
- **WHEN** penjual di halaman Toko menggeser pin dan mengubah radius menjadi 2 km lalu menyimpan
- **THEN** lingkaran mengikuti nilai, titik dan radius tersimpan, dan muat ulang menampilkan keduanya
- **E2E**: mobile-maps-C08 (maestro; android)

#### Scenario: Gunakan lokasi saya
- **WHEN** penjual mengetuk "Gunakan lokasi saya" dengan GPS valid
- **THEN** pin pindah ke lokasi perangkat dan peta berpusat di sana
- **E2E**: mobile-maps-C09 (maestro; android)

#### Scenario: Radius di luar batas
- **WHEN** penjual memasukkan radius di bawah minimum global
- **THEN** simpan dinonaktifkan dengan pesan batas dan tidak ada request
- **E2E**: mobile-maps-N03 (flutter widget test; android)

#### Scenario: Lokasi palsu ditolak
- **WHEN** penjual memakai "Gunakan lokasi saya" dari lokasi mock
- **THEN** pin tidak berpindah dan pesan penolakan tampil
- **E2E**: mobile-maps-N04 (flutter widget test; android)

### Requirement: Peta titik pembeli pada detail pesanan penjual
Sistem SHALL menampilkan jarak ke pembeli sebelum pesanan ACCEPTED tanpa pin atau alamat, dan menampilkan pin titik antar pembeli pada peta hanya sejak ACCEPTED; permintaan pesanan milik toko lain SHALL dijawab 404.
**FRD**: SEL-ORD-01, SEC-25/27

#### Scenario: Pin muncul setelah menerima
- **WHEN** penjual membuka pesanan PENDING_SELLER lalu menerimanya
- **THEN** sebelum diterima hanya jarak tampil, setelah diterima `order_buyer_map` menampilkan pin titik antar
- **E2E**: mobile-maps-C10 (maestro; android)

#### Scenario: Pesanan toko lain
- **WHEN** penjual meminta detail pesanan toko lain
- **THEN** respons 404 dan tidak ada koordinat di respons
- **E2E**: mobile-maps-M01 (playwright; api)
