## ADDED Requirements

### Requirement: Beranda pembeli yang rapi
Sistem SHALL menampilkan pada Beranda pembeli sapaan, pencarian satu baris, chip radius dan mode Daftar | Peta, serta kartu toko dan produk tanpa garis tepi, dan tombol Keluar SHALL berada di Profil, bukan di Beranda; semua identifier lama dipertahankan.
**FRD**: BUY-DISC-01

#### Scenario: Beranda terisi
- **WHEN** pembeli login dengan toko di sekitar
- **THEN** pencarian, chip radius, mode, dan kartu toko tampil, dan tidak ada tombol Keluar di Beranda
- **E2E**: mobile-ui-polish-C02 (maestro; android)

#### Scenario: Keluar dari Profil
- **WHEN** pembeli membuka tab Profil lalu mengetuk Keluar
- **THEN** sesi berakhir dan layar masuk tampil
- **E2E**: mobile-ui-polish-C07 (maestro; android)

### Requirement: Navigasi bawah pembeli
Sistem SHALL menyediakan navigasi bawah Beranda, Pesanan, Keranjang, dan Profil pada layar akar pembeli; Keranjang SHALL dinonaktifkan saat offline sesuai NFR-09 dan tombol Kembali sistem dari tab non-Beranda SHALL kembali ke Beranda.
**FRD**: BUY-DISC-01

#### Scenario: Pindah tab
- **WHEN** pembeli mengetuk Pesanan lalu Profil
- **THEN** layar yang sesuai tampil dengan tab aktif ditandai
- **E2E**: mobile-ui-polish-C08 (maestro; android)

#### Scenario: Keranjang saat offline
- **WHEN** perangkat offline dan pembeli mengetuk tab Keranjang
- **THEN** tab tidak membuka keranjang dan pesan offline yang sudah ada tampil
- **E2E**: mobile-ui-polish-E02 (flutter widget test; android)

### Requirement: Tata letak responsif pembeli
Sistem SHALL memuat seluruh layar pembeli tanpa overflow pada lebar 320 px, skala teks 1,3, dan tablet 800x1280 dengan konten dibatasi lebar maksimum 640, tanpa mengunci orientasi.
**FRD**: BUY-DISC-01

#### Scenario: Layar kecil dan teks besar
- **WHEN** Beranda, keranjang, checkout, dan detail pesanan dirender pada 320x568 dengan skala teks 1,3
- **THEN** tidak ada galat tata letak
- **E2E**: mobile-ui-polish-C09 (flutter widget test; android)
