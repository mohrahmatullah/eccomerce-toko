## ADDED Requirements

### Requirement: T14 Komplain saat serah-terima
Sistem SHALL mengubah `OUT_FOR_DELIVERY → DISPUTED` hanya oleh pembeli pemilik pesanan (keputusan R1), mis. barang tak sesuai atau penjual meminta uang tambahan, dan membekukan job penyelesaian; penjual yang mencoba menerima `403` `FORBIDDEN_ROLE`.
**FRD**: T14, SEC-26

#### Scenario: Pembeli menolak barang sebelum membagikan PIN
- **WHEN** pembeli mengajukan komplain `WRONG_ITEM` saat pesanan `OUT_FOR_DELIVERY` dan belum ada PIN terverifikasi
- **THEN** status `DISPUTED`, satu `disputes` `OPEN` dengan `seller_deadline_at = now + dispute_seller_response_hours` (24 jam), PIN tidak lagi dapat diverifikasi penjual
- **E2E**: disputes-refunds-C01 (playwright; api)

#### Scenario: Penjual mencoba memicu
- **WHEN** token penjual memanggil `POST /buyer/orders/{id}/disputes`
- **THEN** `403` `FORBIDDEN_ROLE` "Anda tidak berhak mengakses ini." dan status tidak berubah
- **E2E**: disputes-refunds-M02 (playwright; api)

### Requirement: T16 Komplain setelah diterima
Sistem SHALL mengubah `DELIVERED_PAID → DISPUTED` oleh pembeli dalam `complaint_window_hours` (default 24, rentang 6–72) dengan alasan enum dan bukti sesuai aturan; menahan job `COMPLETE_ORDER`; memberi notifikasi penjual dan admin.
**FRD**: T16

#### Scenario: Dalam jendela
- **WHEN** pembeli mengajukan komplain `DAMAGED` 3 jam setelah `delivered_at` dengan 2 foto terverifikasi
- **THEN** status `DISPUTED`, `COMPLETE_ORDER` ditahan, notifikasi `komplain_baru_penjual` masuk outbox
- **E2E**: disputes-refunds-C01 (playwright; api)

#### Scenario: Jendela habis
- **WHEN** komplain diajukan 25 jam setelah `delivered_at` (`complaint_window_hours`=24)
- **THEN** `422` `COMPLAINT_WINDOW_CLOSED` "Batas waktu komplain sudah berakhir." dan tidak ada sengketa dibuat
- **E2E**: disputes-refunds-N01 (playwright; api)

### Requirement: Form komplain pembeli valid
Sistem SHALL menerima `DisputeInput`: alasan ∈ {`NOT_RECEIVED`,`WRONG_ITEM`,`DAMAGED`,`QUANTITY_SHORT`,`QUALITY_BAD`,`OVERCHARGED`,`OTHER`}, item terdampak + qty, `requested_amount` ≤ `total_amount`, deskripsi 10–1000 karakter, 1–5 foto (≤5 MB; jpg/png/webp) dan ≤1 video (≤30 detik, ≤30 MB, mp4); foto wajib kecuali `NOT_RECEIVED`/`OVERCHARGED`; satu sengketa aktif per order; header `Idempotency-Key` wajib.
**FRD**: BUY-DSP-01

#### Scenario: Pengajuan lengkap
- **WHEN** pembeli mengirim `DAMAGED`, deskripsi "Telur pecah 4 butir dari 10", item qty 4, `requested_amount` 12000 dan 2 `media_ids`
- **THEN** `201` dengan `Dispute` status `OPEN`; `Idempotency-Replay` pada pengiriman ulang
- **E2E**: disputes-refunds-C02 (maestro; android)

#### Scenario: Input tidak valid
- **WHEN** deskripsi 9 karakter, atau `DAMAGED` tanpa foto, atau 6 foto, atau video 31 detik, atau `requested_amount` melebihi total
- **THEN** `400` `VALIDATION_ERROR` "Data komplain tidak valid." dengan `details[]` per field dan tidak ada sengketa dibuat
- **E2E**: disputes-refunds-N02 (playwright; api)

#### Scenario: Sengketa ganda
- **WHEN** pembeli mengajukan komplain kedua pada order yang sudah punya sengketa aktif
- **THEN** `409` `ALREADY_EXISTS` "Sudah ada komplain aktif untuk pesanan ini."
- **E2E**: disputes-refunds-E04 (playwright; api)

#### Scenario: Tanpa Idempotency-Key atau payload berbeda
- **WHEN** header tidak dikirim, atau key yang sama dipakai dengan payload lain
- **THEN** `400` `VALIDATION_ERROR` / `422` `IDEMPOTENCY_KEY_REUSED` "Kunci idempotensi sudah dipakai dengan data berbeda."
- **E2E**: disputes-refunds-N04 (playwright; api)

#### Scenario: Error form di aplikasi
- **WHEN** pembeli mengirim form dengan deskripsi pendek di APK Pembeli
- **THEN** pesan "Deskripsi minimal 10 karakter" tampil di bawah kolom dan tombol Kirim tidak mengirim request
- **E2E**: disputes-refunds-N06 (maestro; android)

### Requirement: Bukti komplain tervalidasi
Sistem MUST hanya menerima `media_ids` milik pembeli itu, berstatus `verified_at` (magic-bytes lolos); media lain atau tidak terverifikasi ditolak.
**FRD**: BUY-DSP-01, SEC-36 (pemakaian)

#### Scenario: Media palsu atau milik orang lain
- **WHEN** `media_ids` berisi berkas dengan magic-bytes salah, atau media milik pembeli lain
- **THEN** `400` `VALIDATION_ERROR` untuk berkas salah dan `404` `NOT_FOUND` untuk media orang lain; tidak ada sengketa dibuat
- **E2E**: disputes-refunds-M04 (playwright; api)

### Requirement: Unggah gagal antre ulang
Sistem SHALL, di APK Pembeli, mengantre ulang unggahan bukti yang gagal dan menandainya sampai berhasil sebelum sengketa dikirim.
**FRD**: BUY-DSP-01 (EC)

#### Scenario: Jaringan putus saat unggah
- **WHEN** koneksi mati di tengah unggah foto lalu pulih
- **THEN** layar menampilkan "Mengunggah ulang…" lalu foto berstatus selesai dan tombol Kirim aktif
- **E2E**: disputes-refunds-E07 (maestro; android)

### Requirement: Tanggapan penjual
Sistem SHALL menyediakan `POST /seller/disputes/{id}/respond` dengan `action` ∈ {`ACCEPT`,`CONTEST`}, pesan, dan `media_ids[]` dalam `dispute_seller_response_hours`; `ACCEPT` menjalankan T17 langsung; `CONTEST` mengubah status ke `SELLER_RESPONDED`.
**FRD**: SEL-DSP-01, §3.7 (Penjual setuju/menolak)

#### Scenario: Setuju refund
- **WHEN** penjual memilih `ACCEPT` pada sengketa `OPEN`
- **THEN** sengketa `RESOLVED_REFUND`, order `REFUNDED`, `refund_ledger` dibuat
- **E2E**: disputes-refunds-C01 (playwright; api)

#### Scenario: Bantah dengan bukti
- **WHEN** penjual memilih `CONTEST` dengan teks dan 1 foto
- **THEN** status `SELLER_RESPONDED`, bukti tersimpan dengan `side=SELLER`, antrean admin diperbarui
- **E2E**: disputes-refunds-C03 (maestro; android)

#### Scenario: Penjual lain
- **WHEN** penjual toko B menanggapi sengketa toko A
- **THEN** `404` `NOT_FOUND` dan sengketa tidak berubah
- **E2E**: disputes-refunds-M01 (playwright; api)

### Requirement: Tanpa jawaban dianggap setuju
Sistem SHALL, lewat job `DISPUTE_SELLER_DEADLINE` pada `seller_deadline_at`, menganggap penjual setuju bila belum menanggapi dan menjalankan T17.
**FRD**: §3.7, SYS-01 (`DISPUTE_SELLER_DEADLINE`)

#### Scenario: 24 jam berlalu
- **WHEN** `Clock` maju 24 jam + 1 detik tanpa tanggapan
- **THEN** order `REFUNDED`, sengketa `RESOLVED_REFUND`, ledger `PENDING`; bila penjual sudah menanggapi job `SKIPPED`
- **E2E**: disputes-refunds-E01 (playwright; api)

### Requirement: T17 Sengketa menjadi refund
Sistem SHALL mengubah `DISPUTED → REFUNDED` oleh mediator atau karena penjual setuju (keputusan `REFUND_FULL`/`REFUND_PARTIAL`), membuat `refund_ledger`, tenggat `refund_settlement_hours`, dan meminta strike penjual.
**FRD**: T17

#### Scenario: Refund parsial
- **WHEN** total pesanan 30000, `requested_amount` 12000 dan mediator memutuskan `REFUND_PARTIAL` 9000
- **THEN** order `REFUNDED`, `decision_amount=9000`, ledger `amount=9000`, `due_at = now + 48 jam`, strike `SELLER_DISPUTE_LOST` `[DERIVED]` diminta
- **E2E**: disputes-refunds-C04 (playwright; web)

### Requirement: T18 Komplain ditolak
Sistem SHALL mengubah `DISPUTED → COMPLETED` oleh mediator dengan `REJECT_COMPLAINT`; bila terbukti fiktif meminta strike `BUYER_FALSE_CLAIM`.
**FRD**: T18

#### Scenario: Ditolak dengan catatan
- **WHEN** mediator memutus `REJECT_COMPLAINT` dengan catatan "Log PIN dan GPS valid, foto tidak cocok"
- **THEN** order `COMPLETED`, sengketa `RESOLVED_REJECTED`, strike pembeli diminta bila ditandai fiktif
- **E2E**: disputes-refunds-C04 (playwright; web)

### Requirement: T19 Sanggahan ditolak
Sistem SHALL mengubah `DISPUTED → DELIVERY_FAILED` oleh mediator (`DELIVERY_FAILED_UPHELD`) dan mengonfirmasi strike `BUYER_NO_SHOW`.
**FRD**: T19

#### Scenario: Sanggahan pembeli ditolak
- **WHEN** sengketa berasal dari T21 dan mediator memutus `DELIVERY_FAILED_UPHELD`
- **THEN** order kembali `DELIVERY_FAILED`, sengketa `RESOLVED_DELIVERY_FAILED`, strike pembeli dikonfirmasi
- **E2E**: disputes-refunds-E02 (playwright; api)

### Requirement: T21 Pembeli menyanggah pengantaran gagal
Sistem SHALL mengizinkan `DELIVERY_FAILED → DISPUTED` oleh pembeli dalam `delivery_failed_contest_hours` (24 jam `[DERIVED]`) sejak pengantaran dinyatakan gagal, dengan alasan `DELIVERY_FAILED_CONTEST`, dan menjalankan job `FINALIZE_DELIVERY_FAILED` yang menjadikan status final setelah jendela habis (keputusan R2).
**FRD**: T12 (sanggah), §5.2 trigger `('DELIVERY_FAILED','DISPUTED')`, keputusan R2

#### Scenario: Sanggah dalam 24 jam
- **WHEN** pembeli menyanggah 10 jam setelah `DELIVERY_FAILED`
- **THEN** status `DISPUTED` dengan `reason=DELIVERY_FAILED_CONTEST` dan sengketa `OPEN`
- **E2E**: disputes-refunds-E02 (playwright; api)

#### Scenario: Jendela habis
- **WHEN** pembeli menyanggah 25 jam setelah gagal, atau job final sudah berjalan
- **THEN** `422` `COMPLAINT_WINDOW_CLOSED` dan `is_final=true`
- **E2E**: disputes-refunds-E02 (playwright; api)

### Requirement: Panel mediasi admin
Sistem SHALL menyediakan `/admin/disputes` berurutan menurut `admin_sla_at`, menampilkan bukti pembeli, bantahan penjual, log PIN/GPS/riwayat kedua pihak, dan keputusan `REFUND_FULL`, `REFUND_PARTIAL(nominal)`, `REJECT_COMPLAINT`, `MINTA_BUKTI_TAMBAHAN` dengan catatan wajib, hanya oleh `DISPUTE_MEDIATOR` dan `SUPER_ADMIN`; keputusan memerlukan re-auth `[VERIFY]` mengikuti SEC-03.
**FRD**: ADM-DSP-01, §6.7

#### Scenario: Keputusan parsial
- **WHEN** mediator membuka sengketa, memilih `REFUND_PARTIAL` 9000 dan menulis catatan
- **THEN** keputusan tersimpan (`decided_by`, `decided_at`), order `REFUNDED`, audit log bertambah, pesan `keputusan_sengketa` masuk outbox
- **E2E**: disputes-refunds-C04 (playwright; web)

#### Scenario: Tanpa catatan atau tanpa nominal
- **WHEN** keputusan dikirim tanpa catatan, atau `REFUND_PARTIAL` tanpa `amount`
- **THEN** `400` `VALIDATION_ERROR` "Catatan keputusan wajib diisi." dan sengketa tidak berubah
- **E2E**: disputes-refunds-N05 (playwright; web)

#### Scenario: Peran bukan mediator
- **WHEN** `OPS_ADMIN` atau `SUPPORT_VIEWER` memanggil `POST /admin/disputes/{id}/decision`
- **THEN** `403` `FORBIDDEN_ROLE` dan tombol keputusan tidak tampil
- **E2E**: disputes-refunds-M03 (playwright; api)

### Requirement: Keputusan hanya sekali
Sistem MUST menolak keputusan kedua atau aksi pada sengketa yang sudah `RESOLVED_*` dengan `409` `INVALID_STATE_TRANSITION` tanpa perubahan.
**FRD**: T17, T18, T19

#### Scenario: Keputusan ganda
- **WHEN** dua mediator menekan keputusan bersamaan pada sengketa yang sama
- **THEN** satu berhasil, yang lain `409` `INVALID_STATE_TRANSITION`; ledger dibuat sekali
- **E2E**: disputes-refunds-N03 (playwright; api)

### Requirement: Minta bukti tambahan
Sistem SHALL menyediakan `POST /admin/disputes/{id}/request-evidence` `{to, message}` yang mengirim permintaan ke pembeli atau penjual dan menahan SLA sampai bukti masuk.
**FRD**: ADM-DSP-01, §6.7

#### Scenario: Minta ke penjual
- **WHEN** mediator meminta bukti tambahan ke `SELLER`
- **THEN** pesan tersimpan di `dispute_messages` (`sender_role=ADMIN`), penjual dinotifikasi
- **E2E**: disputes-refunds-E05 (playwright; api)

### Requirement: SLA mediasi
Sistem SHALL mengisi `admin_sla_at = now + dispute_admin_sla_hours` (72 jam, rentang 24–168) dan, lewat `DISPUTE_ADMIN_SLA_ALERT`, memberi alert ketika SLA terlewati tanpa keputusan.
**FRD**: §3.7, SYS-01 (`DISPUTE_ADMIN_SLA_ALERT`)

#### Scenario: SLA lewat
- **WHEN** `Clock` maju 72 jam + 1 detik pada sengketa `UNDER_REVIEW`
- **THEN** alert admin terkirim sekali dan sengketa naik di puncak antrean dengan penanda "Lewat SLA"
- **E2E**: disputes-refunds-E06 (playwright; api)

### Requirement: Pantau sengketa dan pesan
Sistem SHALL menampilkan ke pembeli status sengketa (`OPEN`, `SELLER_RESPONDED`, `UNDER_REVIEW`, `RESOLVED_REFUND`, `RESOLVED_REJECTED`), pesan dan bukti tambahan dengan maksimal 10 pesan dari pembeli; pesan ke-11 ditolak.
**FRD**: BUY-DSP-02

#### Scenario: Pesan ke-11
- **WHEN** pembeli mengirim pesan ke-11 pada sengketa yang sama
- **THEN** `422` `DISPUTE_MESSAGE_LIMIT` "Batas 10 pesan tercapai." `[DERIVED]` dan pesan tidak tersimpan
- **E2E**: disputes-refunds-E05 (playwright; api)

#### Scenario: Status terlihat di aplikasi
- **WHEN** pembeli membuka daftar sengketa di APK
- **THEN** status dan linimasa sengketa tampil sesuai server
- **E2E**: disputes-refunds-C02 (maestro; android)

### Requirement: Perlindungan pembeli dan keadilan mediasi
Sistem SHALL menjamin layar PIN menampilkan peringatan sebelum PIN dibagikan, jendela komplain dengan bukti, mediasi dengan akses log PIN/GPS/waktu kepada mediator untuk klaim `NOT_RECEIVED`, dan sanksi bila penjual wanprestasi.
**FRD**: SEC-26, G4

#### Scenario: NOT_RECEIVED setelah PIN
- **WHEN** pembeli mengajukan `NOT_RECEIVED` pada pesanan `DELIVERED_PAID` dan mediator membuka sengketa
- **THEN** panel menampilkan `verified_at` PIN, `seller_gps`, `seller_distance_m` dan waktu; tanpa foto tetap diterima untuk alasan itu
- **E2E**: disputes-refunds-C04 (playwright; web)

### Requirement: Otorisasi dan kepemilikan sengketa
Sistem MUST membatasi `/buyer/disputes*` pada pembeli pemilik, `/seller/disputes*` pada penjual toko pemilik, `/admin/disputes*` pada admin berizin; objek orang lain `404` `NOT_FOUND`, peran salah `403` `FORBIDDEN_ROLE`, dan halaman admin ditolak untuk seller.
**FRD**: §2.2, BUY-DSP-02, SEL-DSP-01, ADM-DSP-01

#### Scenario: IDOR pembeli
- **WHEN** pembeli B membuka `/buyer/disputes/{id}` milik pembeli A atau mengajukan komplain pada order A
- **THEN** `404` `NOT_FOUND` dan tidak ada data bocor
- **E2E**: disputes-refunds-M01 (playwright; api)

#### Scenario: URL admin oleh penjual
- **WHEN** penjual membuka `/admin/disputes` langsung
- **THEN** halaman penolakan "Anda tidak berhak mengakses halaman ini."
- **E2E**: disputes-refunds-M05 (playwright; web)

#### Scenario: Penjual menanggapi dari web
- **WHEN** penjual membuka detail sengketa di `/seller/disputes/[id]`, memilih Bantah dengan teks dan foto
- **THEN** status `SELLER_RESPONDED` dan batas waktu tanggapan terlihat
- **E2E**: disputes-refunds-C05 (playwright; web)
