## ADDED Requirements

### Requirement: Refund sebagai kewajiban tunai penjual
Sistem SHALL mencatat setiap T17 di `refund_ledger` (`amount > 0`, `due_at = now + refund_settlement_hours`, status `PENDING`) sebagai kewajiban tunai penjual karena platform tidak memegang dana.
**FRD**: G4, §3.7 (Eksekusi refund), T20

#### Scenario: Ledger dibuat
- **WHEN** sengketa diputuskan `REFUND_FULL` untuk pesanan total 30000
- **THEN** ledger `amount=30000`, `status='PENDING'`, `due_at = now + 48 jam` (`refund_settlement_hours`=48), satu ledger per sengketa (`dispute_id` unik)
- **E2E**: disputes-refunds-C01 (playwright; api)

### Requirement: Penjual menandai sudah membayar
Sistem SHALL menyediakan `POST /seller/refunds/{id}/mark-paid` `{proof_media_id?, note}` yang mengubah ledger `PENDING → SELLER_CLAIMS_PAID` hanya oleh penjual toko pemilik.
**FRD**: SEL-DSP-01, §6.6, T20

#### Scenario: Tandai dengan bukti
- **WHEN** penjual mengirim `mark-paid` dengan foto bukti transfer
- **THEN** ledger `SELLER_CLAIMS_PAID`, pembeli diminta konfirmasi
- **E2E**: disputes-refunds-C05 (playwright; web)

#### Scenario: Penjual lain atau pembeli
- **WHEN** penjual toko B atau token pembeli memanggil `mark-paid` untuk ledger toko A
- **THEN** `404` `NOT_FOUND` untuk penjual B dan `403` `FORBIDDEN_ROLE` untuk pembeli; ledger tidak berubah
- **E2E**: disputes-refunds-M06 (playwright; api)

### Requirement: Pembeli mengonfirmasi menerima refund
Sistem SHALL menyediakan `POST /buyer/disputes/{id}/refund/confirm` `{received, note?}`: `received=true` → `CONFIRMED_BY_BUYER` dan `settled_at`; `received=false` menandai laporan belum menerima untuk admin.
**FRD**: BUY-DSP-02, §6.5, T20

#### Scenario: Pembeli konfirmasi
- **WHEN** pembeli mengirim `received=true` pada ledger `SELLER_CLAIMS_PAID`
- **THEN** ledger `CONFIRMED_BY_BUYER`, `settled_at` terisi, order tetap `REFUNDED`
- **E2E**: disputes-refunds-C01 (playwright; api)

#### Scenario: Pembeli belum menerima
- **WHEN** pembeli mengirim `received=false` dengan catatan
- **THEN** ledger tetap tidak final dan muncul di antrean admin dengan penanda "Dilaporkan belum diterima"
- **E2E**: disputes-refunds-E03 (playwright; api)

### Requirement: Cek penyelesaian dan wanprestasi
Sistem SHALL, lewat `REFUND_SETTLEMENT_CHECK` pada `due_at`, menandai ledger tanpa konfirmasi untuk admin; mediator dapat `mark-defaulted` bila pembeli melaporkan belum menerima, yang menyetel `DEFAULTED`, menangguhkan toko dan meminta strike `SELLER_REFUND_DEFAULT` serta blacklist progresif.
**FRD**: §3.7, T20, SYS-01 (`REFUND_SETTLEMENT_CHECK`)

#### Scenario: Wanprestasi
- **WHEN** `Clock` melewati `due_at` (48 jam), pembeli melaporkan `received=false`, lalu mediator memanggil `POST /admin/refunds/{id}/mark-defaulted`
- **THEN** ledger `DEFAULTED`, toko `SUSPENDED`, strike `SELLER_REFUND_DEFAULT` diminta; order tetap `REFUNDED` (T20)
- **E2E**: disputes-refunds-E03 (playwright; api)

#### Scenario: Tanpa laporan pembeli
- **WHEN** `due_at` lewat tanpa konfirmasi dan tanpa laporan
- **THEN** tidak ada `DEFAULTED` otomatis; admin mendapat penanda untuk ditindak
- **E2E**: disputes-refunds-E03 (playwright; api)

### Requirement: Paksa penyelesaian oleh admin
Sistem SHALL menyediakan `POST /admin/refunds/{id}/force` untuk mediator dan `SUPER_ADMIN` yang menyetel ledger `FORCED_BY_ADMIN` dengan catatan dan audit.
**FRD**: §6.7, T20

#### Scenario: Paksa
- **WHEN** mediator memanggil `force` dengan catatan "Bukti transfer valid"
- **THEN** ledger `FORCED_BY_ADMIN`, `settled_at` terisi, entri `admin_audit_logs` ditambah
- **E2E**: disputes-refunds-C04 (playwright; web)

### Requirement: Aturan nominal dan retur
Sistem MUST menjaga `0 < decision_amount ≤ total_amount` untuk refund, mewajibkan `amount` pada `REFUND_PARTIAL`, dan mendukung `return_required=true` yang memerlukan konfirmasi pengambilan barang dari kedua sisi.
**FRD**: §3.7 (Retur barang), §5.2 `dispute_amount_chk`

#### Scenario: Nominal melebihi total
- **WHEN** mediator mengirim `REFUND_PARTIAL` dengan `amount` 31000 untuk total 30000
- **THEN** `400` `VALIDATION_ERROR` "Nominal melebihi total pesanan." dan tidak ada ledger
- **E2E**: disputes-refunds-N03 (playwright; api)

#### Scenario: Retur wajib
- **WHEN** keputusan `return_required=true` dan penjual menandai barang diambil
- **THEN** ledger menampilkan status retur "Menunggu konfirmasi pembeli" `[ASSUMPTION]` sampai pembeli mengonfirmasi
- **E2E**: disputes-refunds-E05 (playwright; api)

### Requirement: Final order REFUNDED hanya ubah ledger
Sistem MUST menjaga order `REFUNDED` final: hanya `refund_ledger.status` yang boleh berubah (`PENDING`→`SELLER_CLAIMS_PAID`/`CONFIRMED_BY_BUYER`/`FORCED_BY_ADMIN`/`DEFAULTED`); transisi order lain `409` `INVALID_STATE_TRANSITION`.
**FRD**: T20

#### Scenario: Ubah order REFUNDED
- **WHEN** admin atau penjual mencoba memindahkan order `REFUNDED` ke `COMPLETED`
- **THEN** `409` `INVALID_STATE_TRANSITION` dan trigger DB menolak UPDATE langsung
- **E2E**: disputes-refunds-N03 (playwright; api)

### Requirement: Otorisasi refund admin
Sistem MUST membatasi `mark-defaulted` dan `force` pada `DISPUTE_MEDIATOR` dan `SUPER_ADMIN`; `OPS_ADMIN`, `SUPPORT_VIEWER` `403` `FORBIDDEN_ROLE`.
**FRD**: §6.7, §2.2

#### Scenario: Ops admin
- **WHEN** `OPS_ADMIN` memanggil `POST /admin/refunds/{id}/force`
- **THEN** `403` `FORBIDDEN_ROLE` dan ledger tidak berubah
- **E2E**: disputes-refunds-M03 (playwright; api)
