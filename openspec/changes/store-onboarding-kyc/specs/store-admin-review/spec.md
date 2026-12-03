## ADDED Requirements

### Requirement: Antrean dan keputusan verifikasi toko
**FRD**: ADM-STO-01
Admin dengan peran `OPS_ADMIN` atau `SUPER_ADMIN` SHALL dapat melihat daftar toko dengan filter status (`PENDING_REVIEW`, `ACTIVE`, `SUSPENDED`, `REJECTED`) serta menyetujui, menolak (alasan wajib), menangguhkan (alasan + durasi), dan mengaktifkan toko; setiap aksi SHALL menulis `admin_audit_logs` dan membuat baris outbox `toko_disetujui` atau `toko_ditolak`.

#### Scenario: Approve toko
- **WHEN** OPS_ADMIN menekan "Setujui" pada toko `PENDING_REVIEW`
- **THEN** status menjadi `ACTIVE`, `approved_by` dan `approved_at` terisi, toko tampil di discovery, dan audit log tercatat
- **E2E**: store-onboarding-kyc-C08 (playwright; web)

#### Scenario: Reject tanpa alasan
- **WHEN** admin menolak toko dengan alasan kosong
- **THEN** sistem menolak dengan 400 `VALIDATION_ERROR` "Alasan wajib diisi." dan status tetap `PENDING_REVIEW`
- **E2E**: store-onboarding-kyc-N08 (playwright; web)

#### Scenario: Peran tidak berhak
- **WHEN** `SUPPORT_VIEWER` atau `DISPUTE_MEDIATOR` memanggil `POST /admin/stores/{id}/approve` atau membuka tombolnya
- **THEN** tombol tidak tampil dan API menolak dengan 403 `FORBIDDEN_ROLE` "Anda tidak memiliki akses." tanpa perubahan status
- **E2E**: store-onboarding-kyc-M03 (playwright; web)

#### Scenario: Penjual ditolak mengajukan ulang
- **WHEN** penjual dengan toko `REJECTED` memperbaiki data dan mengirim ulang
- **THEN** status kembali `PENDING_REVIEW` dengan alasan penolakan lama tersimpan di riwayat
- **E2E**: store-onboarding-kyc-E06 (playwright; web)

### Requirement: Penampil dokumen KYC terlindungi
**FRD**: ADM-STO-01
Sistem SHALL menyajikan dokumen KYC hanya lewat `GET /admin/stores/{id}/documents/{doc_id}/url` berupa URL bertanda tangan berumur 60 dtk, dengan watermark admin id pada tampilan, dan mencatat setiap akses ke audit log.

#### Scenario: Buka dokumen
- **WHEN** OPS_ADMIN membuka foto KTP
- **THEN** gambar tampil dengan watermark admin id dan audit log mencatat akses
- **E2E**: store-onboarding-kyc-C09 (playwright; web)

#### Scenario: URL kedaluwarsa
- **WHEN** URL bertanda tangan dipakai setelah 60 dtk
- **THEN** penyimpanan menolak akses dan admin harus meminta URL baru
- **E2E**: store-onboarding-kyc-M04 (playwright; api)

### Requirement: Approval lokasi baru dan performa toko
**FRD**: ADM-STO-01
Admin SHALL dapat menyetujui atau menolak `pending_location` (setujui menyalin ke `location` dan mengisi `location_changed_at`) dan melihat performa toko: jumlah pesanan, rasio terima, auto-cancel, rating, strike.

#### Scenario: Setujui lokasi baru
- **WHEN** OPS_ADMIN menyetujui permintaan lokasi
- **THEN** `location` berganti ke titik baru, `pending_location` kosong, dan cache `store:{id}:card` dihapus
- **E2E**: store-onboarding-kyc-C10 (playwright; web)

#### Scenario: Suspend toko dengan order berjalan
- **WHEN** admin menangguhkan toko yang punya pesanan berjalan
- **THEN** toko hilang dari discovery tetapi pesanan berjalan tetap dapat diproses
- **E2E**: store-onboarding-kyc-M05 (playwright; api)
