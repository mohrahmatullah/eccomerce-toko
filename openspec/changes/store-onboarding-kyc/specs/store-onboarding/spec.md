## ADDED Requirements

### Requirement: Wizard registrasi toko 4 langkah dengan draft
**FRD**: SEL-AUTH-01
Sistem SHALL menyediakan wizard 4 langkah (1 nomor WA + OTP, 2 data pemilik + password, 3 data toko + titik peta + radius awal, 4 dokumen KYC + persetujuan syarat mitra) di APK Penjual dan Web `/seller/register`, menyimpan draft per langkah, dan mengubah toko menjadi `PENDING_REVIEW` di akhir wizard. Nama toko 3–60 karakter, slug unik otomatis, foto ≤ 5 MB, radius awal dalam `[radius_global_min_m, radius_global_max_m]`.

#### Scenario: Wizard selesai
- **WHEN** calon penjual menyelesaikan langkah 1 sampai 4 dengan data valid
- **THEN** toko berstatus `PENDING_REVIEW`, penjual dapat login dan hanya melihat status verifikasi serta menyiapkan produk, dan toko tidak tampil ke pembeli
- **E2E**: store-onboarding-kyc-C01 (playwright; web)

#### Scenario: Wizard di APK
- **WHEN** calon penjual mengisi wizard di APK Penjual dengan GPS asli dan menekan "Gunakan lokasi saya"
- **THEN** layar status "Menunggu verifikasi" tampil
- **E2E**: store-onboarding-kyc-C02 (maestro; android)

#### Scenario: Resume draft setelah putus
- **WHEN** koneksi putus di langkah 3 lalu penjual login lagi
- **THEN** wizard dibuka di langkah 3 dengan data langkah 1–2 terisi
- **E2E**: store-onboarding-kyc-E01 (playwright; web)

#### Scenario: Radius awal di luar batas
- **WHEN** penjual mengirim radius awal di bawah `radius_global_min_m` atau di atas `radius_global_max_m`
- **THEN** sistem menolak dengan 400 `VALIDATION_ERROR` "Radius harus antara batas minimum dan maksimum." dan draft tidak berubah
- **E2E**: store-onboarding-kyc-N01 (playwright; api)

### Requirement: Verifikasi KYC dan keunikan KTP
**FRD**: G11
Sistem SHALL mewajibkan foto KTP, selfie memegang KTP, dan foto depan toko sebelum toko masuk `PENDING_REVIEW`, menyimpan NIK terenkripsi (`ktp_enc`), hash unik (`ktp_hash`) dan 4 digit terakhir (`ktp_last4`), serta menolak satu KTP untuk lebih dari satu toko aktif. NIK SHALL 16 digit dengan kode provinsi dari daftar `[VERIFY]` (frd-review A5).

#### Scenario: KTP sudah dipakai
- **WHEN** penjual mengirim NIK yang `ktp_hash`-nya sudah dimiliki toko lain
- **THEN** sistem menolak dengan 409 `ALREADY_EXISTS` "KTP sudah terdaftar pada toko lain." dan tidak membuat toko
- **E2E**: store-onboarding-kyc-N02 (playwright; api)

#### Scenario: Dokumen kurang
- **WHEN** penjual menekan "Kirim" di langkah 4 tanpa foto selfie KTP
- **THEN** layar menampilkan "Lengkapi semua dokumen KYC." dan status tetap `DRAFT`
- **E2E**: store-onboarding-kyc-N03 (playwright; web)

#### Scenario: NIK tidak tersimpan polos
- **WHEN** toko selesai didaftarkan
- **THEN** kolom `ktp_enc` terisi ciphertext, `ktp_last4` 4 digit, dan respons API admin hanya menampilkan 4 digit terakhir
- **E2E**: store-onboarding-kyc-C03 (playwright; api)

### Requirement: Titik toko dalam area layanan
**FRD**: SEL-AUTH-01
Sistem SHALL menolak titik toko di luar poligon aktif `service_areas` (bila ada poligon aktif) dengan `OUT_OF_SERVICE_AREA`, dan di APK menolak titik yang dibuat dengan mock location.

#### Scenario: Di luar area layanan
- **WHEN** penjual menetapkan titik toko di luar semua `service_areas` aktif
- **THEN** sistem menolak dengan 422 `OUT_OF_SERVICE_AREA` "Lokasi toko di luar wilayah layanan." [DERIVED status 422] dan tidak menyimpan titik
- **E2E**: store-onboarding-kyc-N04 (playwright; api)

### Requirement: Akses onboarding hanya untuk penjual
**FRD**: §2.2
Sistem SHALL menolak endpoint onboarding dan pengaturan toko untuk token `BUYER` dan admin, serta halaman `/seller/*` untuk non-penjual, dengan `FORBIDDEN_ROLE`; teks antarmuka SHALL berbahasa id-ID.

#### Scenario: Token pembeli ke onboarding
- **WHEN** token `BUYER` memanggil `POST /seller/store/onboarding` atau membuka `/seller/register/step-3` langsung
- **THEN** sistem menolak dengan 403 `FORBIDDEN_ROLE` "Anda tidak memiliki akses." dan tidak mengubah data
- **E2E**: store-onboarding-kyc-M01 (playwright; api)
