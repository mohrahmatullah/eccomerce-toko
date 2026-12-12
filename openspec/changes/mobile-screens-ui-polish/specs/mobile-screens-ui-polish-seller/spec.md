## ADDED Requirements

### Requirement: Detail pesanan dan serah-terima penjual rapi
Sistem SHALL menampilkan detail pesanan penjual dengan pil status, hitung mundur, kartu pembeli, kartu item dan total tunai, galat aksi sebagai pita merah dekat aksi, satu aksi utama oranye per status; dan layar serah-terima dengan total tunai, sisa percobaan PIN, kolom PIN, galat atau kunci sebagai pita, serta Verifikasi PIN oranye, tanpa overflow pada 320x568 skala 1,3 dan tablet 800x1280.
**FRD**: SEL-ORD-01, SEL-ORD-04

#### Scenario: Pesanan baru dan serah-terima pada layar kecil dan tablet
- **WHEN** detail pesanan menunggu penjual dan layar serah-terima dibuka pada 320x568 skala 1,3 dan 800x1280
- **THEN** tidak ada overflow, tombol Terima dan kolom PIN tersedia
- **E2E**: mobile-screens-ui-polish-C07 (flutter widget test; android)

### Requirement: Notifikasi, strike, dan dashboard penjual berkartu
Sistem SHALL menampilkan notifikasi (kartu pengaturan nada, kartu per notifikasi dengan aksi di baris bawah, keadaan kosong), strike (pita peringatan, kartu per strike dengan status titik + teks, keadaan kosong), dan dashboard (pil status toko, peringatan sebagai pita, kartu metrik) dengan keadaan memuat dan galat dengan Coba lagi, tanpa overflow pada 320x568 skala 1,3 dan tablet 800x1280.
**FRD**: SEL-NTF-01, SYS-04, SEL-DASH-01

#### Scenario: Notifikasi
- **WHEN** notifikasi dibuka pada 320x568 skala 1,3 dan 800x1280
- **THEN** tidak ada overflow dan aksi Tandai dibaca tetap terjangkau
- **E2E**: mobile-screens-ui-polish-C05 (flutter widget test; android)

#### Scenario: Strike
- **WHEN** daftar strike dengan peringatan dibuka pada 320x568 skala 1,3 dan 800x1280
- **THEN** pita peringatan dan kartu strike tampil tanpa overflow
- **E2E**: mobile-screens-ui-polish-C06 (flutter widget test; android)

#### Scenario: Dashboard
- **WHEN** dashboard dibuka pada 320x568 skala 1,3 dan 800x1280
- **THEN** pil status, pita peringatan, dan kartu metrik tampil tanpa overflow
- **E2E**: mobile-screens-ui-polish-C09 (flutter widget test; android)

### Requirement: Sengketa penjual berkartu
Sistem SHALL menampilkan daftar sengketa penjual sebagai kartu dengan pil status dan keadaan kosong, serta detail sengketa dengan kartu ringkasan, pita batas waktu tanggapan, percakapan, galat sebagai pita, dan aksi yang membungkus di layar sempit, tanpa overflow pada 320x568 skala 1,3 dan tablet 800x1280.
**FRD**: SEL-DSP-01

#### Scenario: Sengketa pada layar kecil dan tablet
- **WHEN** daftar dan detail sengketa dibuka pada 320x568 skala 1,3 dan 800x1280
- **THEN** tidak ada overflow dan identifier lama tetap ada
- **E2E**: mobile-screens-ui-polish-C08 (flutter widget test; android)

### Requirement: Toko saya dan wizard pendaftaran toko rapi
Sistem SHALL menampilkan Toko saya dengan pesan status (alasan penolakan, toko offline, lokasi menunggu, tutup otomatis, pemberitahuan) sebagai pita berikon dan status buka sebagai pil, serta wizard pendaftaran toko dengan lencana langkah, bilah kemajuan, dan ringkasan langkah 4 dalam kartu, tanpa overflow pada 320x568 skala 1,3 dan tablet 800x1280.
**FRD**: SEL-STO-02, SEL-AUTH-01

#### Scenario: Toko saya dan wizard
- **WHEN** Toko saya (aktif) dan wizard langkah 1 dibuka pada 320x568 skala 1,3 dan 800x1280
- **THEN** tidak ada overflow, status buka dan tombol Lanjut tersedia
- **E2E**: mobile-screens-ui-polish-C13 (flutter widget test; android)
