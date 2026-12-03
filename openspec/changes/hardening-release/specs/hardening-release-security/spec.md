## ADDED Requirements

### Requirement: Pemindaian rantai pasok dan rahasia di CI
Pipeline CI SHALL menjalankan `cargo audit`, `cargo deny`, `npm audit`, `flutter pub outdated`, SAST, dan pemindaian rahasia pada setiap merge request, dan SHALL gagal bila ada advisory berseverity tinggi, crate/lisensi terlarang, atau rahasia terdeteksi.
**FRD**: SEC-39

#### Scenario: Pohon bersih lulus
- **WHEN** pipeline berjalan pada pohon tanpa temuan
- **THEN** semua job keamanan hijau dan laporan SARIF/JUnit tersimpan
- **E2E**: hardening-release-C01 (ci-script; ci)

#### Scenario: Rahasia palsu ditanam
- **WHEN** skrip uji menanam token palsu di sebuah file sementara
- **THEN** job pemindai rahasia gagal dan menyebut file tersebut
- **E2E**: hardening-release-N01 (ci-script; ci)

#### Scenario: Dependensi terlarang
- **WHEN** `cargo deny` dijalankan terhadap manifest uji dengan crate terlarang
- **THEN** job gagal
- **E2E**: hardening-release-N02 (ci-script; ci)

### Requirement: Hardening aplikasi Flutter pada kedua APK
Kedua APK SHALL dibangun dengan `--obfuscate --split-debug-info`, R8/ProGuard, `android:allowBackup=false`, cleartext traffic dinonaktifkan, SPKI certificate pinning, minSdk 26, dan `FLAG_SECURE` pada layar PIN dan KYC; koneksi yang gagal pinning SHALL ditolak dan menampilkan "Koneksi tidak aman." [DERIVED teks].
**FRD**: SEC-40

#### Scenario: Manifest dan obfuscation
- **WHEN** CI menganalisis APK debug dan AAB rilis kedua aplikasi
- **THEN** `allowBackup=false`, cleartext off, minSdk 26 terpenuhi dan simbol di-obfuscate dengan berkas debug-info terpisah
- **E2E**: hardening-release-C06 (ci-script; ci)

#### Scenario: FLAG_SECURE aktif
- **WHEN** layar PIN pembeli dan layar KYC penjual terbuka di emulator
- **THEN** `dumpsys window` menunjukkan flag SECURE aktif
- **E2E**: hardening-release-C21 (ci-script; ci)

#### Scenario: Proxy MITM ditolak
- **WHEN** aplikasi dijalankan lewat proxy yang menyajikan sertifikat tidak dipin
- **THEN** `insecure_connection_notice` tampil, tidak ada permintaan yang berhasil dan tidak ada data dimuat
- **E2E**: hardening-release-N04 (maestro; android)

#### Scenario: Keystore masuk repo
- **WHEN** sebuah `*.jks` palsu ditambahkan ke pohon kerja
- **THEN** skrip pemeriksaan gagal dan melaporkan path berkas
- **E2E**: hardening-release-N05 (ci-script; ci)
