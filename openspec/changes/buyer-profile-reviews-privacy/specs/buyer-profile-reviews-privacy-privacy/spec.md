## ADDED Requirements

### Requirement: Persetujuan berversi (PRV-01)
Sistem SHALL mencatat versi dan waktu persetujuan ToS dan Privasi di `consent_log`, dan SHALL menolak endpoint terautentikasi (kecuali `/me/consents`, `/auth/*`, `/public/*`) dengan 403 `CONSENT_REQUIRED` bila versi yang disetujui pengguna lebih lama dari versi terkini; APK menampilkan layar persetujuan non-dismissible.
**FRD**: §7.6 (persetujuan eksplisit dan versi), BUY-AUTH-01 (versi disimpan) [DERIVED: id PRV-01]

#### Scenario: Setujui versi baru
- **WHEN** versi privasi dinaikkan lalu pembeli menekan `consent_accept`
- **THEN** `consent_log` bertambah satu baris dan pembeli masuk ke beranda
- **E2E**: buyer-profile-reviews-privacy-C08 (maestro; android)

#### Scenario: Konsen kedaluwarsa
- **WHEN** pembeli dengan versi lama memanggil `GET /buyer/orders`
- **THEN** sistem menolak dengan 403 `CONSENT_REQUIRED` "Setujui syarat dan kebijakan privasi terbaru." dan tidak mengembalikan data
- **E2E**: buyer-profile-reviews-privacy-N07 (playwright; api)

### Requirement: Ekspor data pribadi (PRV-02)
Sistem SHALL membuat ekspor JSON atas permintaan pengguna (`POST /me/export`) berisi hanya data milik pemintanya (profil, alamat, order, sengketa, ulasan), dibatasi satu permintaan per `export_cooldown_hours`, dapat diunduh lewat URL bertanda tangan ≤ 60 dtk selama `export_file_ttl_hours`, dan menolak akses ke ekspor orang lain.
**FRD**: §7.6 (hak subjek data: ekspor) [DERIVED: id PRV-02, API]

#### Scenario: Ekspor berhasil
- **WHEN** pembeli meminta ekspor lalu mengambil hasilnya
- **THEN** JSON memuat data pembeli itu saja dan tidak memuat data pengguna lain
- **E2E**: buyer-profile-reviews-privacy-C05 (playwright; api)

#### Scenario: Ekspor kedua dalam cooldown
- **WHEN** pembeli meminta ekspor lagi dalam `export_cooldown_hours`
- **THEN** sistem menolak dengan 429 `RATE_LIMITED` "Terlalu banyak permintaan. Coba lagi nanti." dan tidak membuat ekspor baru
- **E2E**: buyer-profile-reviews-privacy-N05 (playwright; api)

#### Scenario: Pembeli baru tanpa data
- **WHEN** pembeli baru meminta ekspor
- **THEN** berkas memuat profil dan array kosong untuk order, alamat, sengketa, ulasan
- **E2E**: buyer-profile-reviews-privacy-E06 (playwright; api)

#### Scenario: Ekspor milik orang lain
- **WHEN** pembeli memanggil `GET /me/export/{id}` milik pembeli lain
- **THEN** sistem menolak dengan 404 `NOT_FOUND` "Data tidak ditemukan."
- **E2E**: buyer-profile-reviews-privacy-M03 (playwright; api)

#### Scenario: Berkas kedaluwarsa
- **WHEN** pembeli membuka ekspor yang melewati `expires_at`
- **THEN** sistem menolak dengan 410 `EXPORT_EXPIRED` "Berkas ekspor sudah kedaluwarsa." dan tidak mengembalikan tautan
- **E2E**: buyer-profile-reviews-privacy-M05 (playwright; api)

### Requirement: Anonimisasi dan retensi data (PRV-03)
Sistem SHALL menjalankan job `ANONYMISE_USER` (idempoten) yang menganonimkan nama, telepon, alamat, snapshot penerima order, dan token perangkat sambil mempertahankan jumlah transaksi, ulasan, strike dan hash blacklist, dan SHALL menjalankan job retensi untuk bukti sengketa (`retention_dispute_evidence_months`) dan KYC (`retention_kyc_months` sejak `stores.closed_at`) serta tidak pernah menghapus `admin_audit_logs` yang lebih muda dari `retention_audit_years`.
**FRD**: §7.6 (hak hapus akun, retensi 24 bulan, audit 5 tahun) [DERIVED: id PRV-03]

#### Scenario: Anonimisasi akun terhapus
- **WHEN** job `ANONYMISE_USER` dijalankan untuk akun yang dihapus
- **THEN** data pribadi ter-scrub, `status='DELETED'`, dan total transaksi order tetap sama
- **E2E**: buyer-profile-reviews-privacy-C10 (playwright; api)

#### Scenario: Job dijalankan ulang
- **WHEN** job yang sama dijalankan dua kali
- **THEN** hasil identik tanpa galat
- **E2E**: buyer-profile-reviews-privacy-E05 (playwright; api)

### Requirement: Kontak DPO, runbook insiden, dan minimisasi lokasi (PRV-04)
Sistem SHALL menyediakan kontak DPO di aplikasi dari `dpo_contact` [VERIFY], dokumen runbook insiden data dengan target pemberitahuan ≤ 3×24 jam, dan SHALL tidak menyimpan lokasi pembeli di luar order, alamat tersimpan, dan peristiwa anomali integritas (`gps_integrity_events` hanya untuk anomali [ASSUMPTION]).
**FRD**: §7.6 (notifikasi insiden, DPO, minimisasi) [DERIVED: id PRV-04]

#### Scenario: Discovery normal tidak menyimpan lokasi
- **WHEN** pembeli menjalankan discovery dengan GPS wajar
- **THEN** tidak ada baris lokasi baru di tabel mana pun selain yang diizinkan
- **E2E**: buyer-profile-reviews-privacy-E08 (playwright; api)

#### Scenario: Runbook insiden tersedia
- **WHEN** CI menjalankan `scripts/check-runbooks.sh`
- **THEN** `docs/runbooks/data-incident.md` ada dan memuat langkah, penanggung jawab, dan batas 3×24 jam
- **E2E**: n/a (dokumen, diverifikasi skrip CI; bukti: log CI)
