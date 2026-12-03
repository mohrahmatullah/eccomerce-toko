## ADDED Requirements

### Requirement: State machine pesanan tunggal
Sistem MUST memvalidasi semua perubahan status pesanan hanya lewat `OrderStateMachine` dan trigger DB `enforce_order_transition`, memakai `SELECT … FOR UPDATE` dan kolom `version`.
**FRD**: G1, §3.3 aturan umum

#### Scenario: Transisi valid menulis riwayat
- **WHEN** penjual menerima pesanan `PENDING_SELLER` dengan `version=1`
- **THEN** status menjadi `ACCEPTED`, `version=2`, dan satu baris `order_status_history` (from `PENDING_SELLER`, to `ACCEPTED`, actor `SELLER`) ditulis di transaksi yang sama
- **E2E**: order-lifecycle-handover-C01 (playwright; api)

#### Scenario: Accept ganda bersamaan
- **WHEN** dua request `accept` dengan `version=1` dikirim bersamaan
- **THEN** satu berhasil, yang lain ditolak `409` `VERSION_CONFLICT` "Pesanan sudah berubah, muat ulang." dan tidak ada perubahan tambahan
- **E2E**: order-lifecycle-handover-E03 (playwright; api)

### Requirement: Transisi tidak valid ditolak
Sistem MUST menolak setiap pasangan status di luar tabel §3.3 dengan `409` `INVALID_STATE_TRANSITION` "Perubahan status tidak diizinkan." tanpa mengubah data.
**FRD**: G1, §3.3 aturan umum

#### Scenario: Semua pasangan tak valid
- **WHEN** untuk tiap pasangan (dari, ke) yang tidak ada di tabel T1–T21 sebuah aksi API mencoba perubahan itu, misalnya `COMPLETED → ACCEPTED` atau `PENDING_SELLER → OUT_FOR_DELIVERY`
- **THEN** respons `409` `INVALID_STATE_TRANSITION`, status dan `version` tidak berubah, dan trigger DB menolak UPDATE langsung dengan `P0001`
- **E2E**: order-lifecycle-handover-N01 (playwright; api)

### Requirement: Daftar status dan penanda final
Sistem SHALL menyediakan 13 status `order_status` sesuai §3.2 dan field `is_final` pada `OrderDetail`; `DELIVERY_FAILED` bersifat non-final selama jendela sanggah 24 jam (keputusan R2).
**FRD**: §3.2

#### Scenario: Penanda final
- **WHEN** pembeli membuka detail pesanan berstatus `AUTO_CANCELLED` lalu `OUT_FOR_DELIVERY`
- **THEN** `is_final` bernilai `true` untuk `AUTO_CANCELLED` dan `false` untuk `OUT_FOR_DELIVERY`; `DELIVERY_FAILED` bernilai `false` sampai `delivery_failed_contest_hours` `[DERIVED]` (default 24) berakhir
- **E2E**: order-lifecycle-handover-E02 (playwright; api)

### Requirement: T2 Terima pesanan
Sistem SHALL mengubah `PENDING_SELLER → ACCEPTED` hanya oleh penjual pemilik toko, sebelum `expires_at`, dengan stok tersedia; efeknya: stok dikurangi, nomor pembeli dibuka (`seller_phone_revealed=true`), job `AUTO_CANCEL_NOT_DISPATCHED` dijadwalkan pada `dispatch_deadline_min`, push ke pembeli.
**FRD**: T2

#### Scenario: Terima tepat waktu
- **WHEN** `expires_at=10:10:00`, penjual menerima pukul 10:04:00, stok produk 10 dan qty 2
- **THEN** status `ACCEPTED`, stok menjadi 8, `dispatch_deadline_at = accepted_at + 90 menit` (`dispatch_deadline_min`), job `AUTO_CANCEL_NOT_DISPATCHED` terdaftar
- **E2E**: order-lifecycle-handover-C01 (playwright; api)

#### Scenario: Stok tidak cukup
- **WHEN** stok tinggal 1 dan qty pesanan 2
- **THEN** `409` `INSUFFICIENT_STOCK` "Stok tidak mencukupi." dan status tetap `PENDING_SELLER`, stok tidak berubah
- **E2E**: order-lifecycle-handover-N04 (playwright; api)

#### Scenario: Terima setelah batas waktu
- **WHEN** penjual menerima pukul 10:10:02 padahal `expires_at=10:10:00` dan worker belum berjalan
- **THEN** `409` `INVALID_STATE_TRANSITION` dan status tidak berubah `[ASSUMPTION]` kode ini dipakai karena §6.1 tak punya kode khusus timeout
- **E2E**: order-lifecycle-handover-N04 (playwright; api)

### Requirement: T3 Tolak pesanan
Sistem SHALL mengubah `PENDING_SELLER → REJECTED_BY_SELLER` oleh penjual dengan `reason_code` ∈ {`OUT_OF_STOCK`,`TOO_FAR`,`STORE_BUSY`,`OTHER`}; stok tidak berubah; `reject rate` penjual dihitung.
**FRD**: T3, SEL-ORD-02

#### Scenario: Tolak dengan alasan
- **WHEN** penjual menolak dengan `reason_code=OUT_OF_STOCK`
- **THEN** status `REJECTED_BY_SELLER`, stok tidak dikurangi, pembeli menerima notifikasi
- **E2E**: order-lifecycle-handover-C04 (playwright; web)

#### Scenario: Tolak tanpa alasan
- **WHEN** `reason_code` kosong atau di luar enum
- **THEN** `400` `VALIDATION_ERROR` "Alasan penolakan wajib diisi." dan status tidak berubah
- **E2E**: order-lifecycle-handover-N05 (playwright; web)

### Requirement: T4 Pembeli batal sebelum diterima
Sistem SHALL mengubah `PENDING_SELLER → CANCELLED_BY_BUYER` oleh pembeli pemilik pesanan tanpa penalti dan menghapus job timeout.
**FRD**: T4

#### Scenario: Batal gratis
- **WHEN** pembeli membatalkan pesanan `PENDING_SELLER` dengan `reason_code=CHANGED_MIND`
- **THEN** status `CANCELLED_BY_BUYER`, tidak ada strike, job `AUTO_CANCEL_SELLER_TIMEOUT` berstatus `SKIPPED` atau dihapus
- **E2E**: order-lifecycle-handover-E01 (playwright; api)

### Requirement: T5 Auto-cancel timeout penjual
Sistem SHALL mengubah `PENDING_SELLER → AUTO_CANCELLED` oleh `SYSTEM` bila `now ≥ expires_at`, menaikkan `seller.missed_orders` dan memberi notifikasi kedua pihak; handler idempoten memeriksa status terkini. Timer default `seller_response_timeout_sec`.
**FRD**: T5

#### Scenario: Timeout 600 detik
- **WHEN** `Clock` dimajukan 601 detik dari `created_at` tanpa respons penjual (`seller_response_timeout_sec=600`)
- **THEN** status `AUTO_CANCELLED`, `missed_orders` +1, dua notifikasi masuk outbox; menjalankan job lagi tidak mengubah apa pun (`SKIPPED`)
- **E2E**: order-lifecycle-handover-E02 (playwright; api)

### Requirement: T6 Mulai menyiapkan
Sistem SHALL mengubah `ACCEPTED → PREPARING` oleh penjual pemilik dan mengirim push ke pembeli.
**FRD**: T6

#### Scenario: Siapkan pesanan
- **WHEN** penjual menekan "Siapkan" pada pesanan `ACCEPTED`
- **THEN** status `PREPARING`, `preparing_at` terisi, riwayat bertambah
- **E2E**: order-lifecycle-handover-C01 (playwright; api)

### Requirement: T7 Pembeli batal setelah diterima
Sistem SHALL mengizinkan `ACCEPTED`/`PREPARING → CANCELLED_BY_BUYER` oleh pembeli; dalam `buyer_free_cancel_window_sec` sejak `accepted_at` tanpa penalti, setelahnya dengan strike `BUYER_LATE_CANCEL`; stok dikembalikan hanya bila `stock_deducted=true`.
**FRD**: T7

#### Scenario: Dalam jendela gratis
- **WHEN** pembeli membatalkan 299 detik setelah `ACCEPTED` (`buyer_free_cancel_window_sec=300`) dan stok awal 10, qty 2 (stok kini 8)
- **THEN** status `CANCELLED_BY_BUYER`, stok kembali 10, tanpa strike
- **E2E**: order-lifecycle-handover-E01 (playwright; api)

#### Scenario: Di luar jendela
- **WHEN** pembeli membatalkan 301 detik setelah `ACCEPTED`
- **THEN** pembatalan berhasil, strike `BUYER_LATE_CANCEL` diminta ke `fraud-reputation`, stok kembali
- **E2E**: order-lifecycle-handover-E01 (playwright; api)

#### Scenario: Setelah dalam perjalanan
- **WHEN** pembeli membatalkan pesanan `OUT_FOR_DELIVERY` lewat jalur T7
- **THEN** `409` `INVALID_STATE_TRANSITION` (jalur itu hanya T13)
- **E2E**: order-lifecycle-handover-N01 (playwright; api)

### Requirement: T8 Penjual batal setelah diterima
Sistem SHALL mengizinkan `ACCEPTED`/`PREPARING → CANCELLED_BY_SELLER` oleh penjual dengan `reason_code` wajib; strike `SELLER_CANCEL` kecuali alasan `BUYER_UNREACHABLE`/`ADDRESS_INVALID` terbukti lewat chat/log; stok kembali.
**FRD**: T8, SEL-ORD-06

#### Scenario: Batal dengan strike
- **WHEN** penjual membatalkan `PREPARING` dengan `reason_code=OUT_OF_STOCK`
- **THEN** status `CANCELLED_BY_SELLER`, stok kembali, strike `SELLER_CANCEL` diminta
- **E2E**: order-lifecycle-handover-C04 (playwright; web)

#### Scenario: Tanpa alasan
- **WHEN** `reason_code` tidak dikirim
- **THEN** `400` `VALIDATION_ERROR` "Alasan pembatalan wajib diisi." dan status tidak berubah
- **E2E**: order-lifecycle-handover-N05 (playwright; web)

### Requirement: T9 Auto-cancel tidak dikirim
Sistem SHALL mengubah `ACCEPTED`/`PREPARING → AUTO_CANCELLED` oleh `SYSTEM` bila `dispatch_deadline_at` terlewati, mengembalikan stok dan meminta strike `SELLER_AUTO_CANCEL`.
**FRD**: T9

#### Scenario: Lewat batas kirim
- **WHEN** `Clock` melewati `dispatch_deadline_at` (90 menit, `dispatch_deadline_min`) dengan status `PREPARING`
- **THEN** status `AUTO_CANCELLED`, stok kembali tepat sekali (flag `stock_deducted` menjadi `false`), strike diminta
- **E2E**: order-lifecycle-handover-E02 (playwright; api)

### Requirement: T10 Mulai antar
Sistem SHALL mengubah `PREPARING → OUT_FOR_DELIVERY` oleh penjual bila GPS penjual dalam radius toko ditambah toleransi `dispatch_radius_tolerance_m` `[DERIVED]` `[VERIFY]` dan integrity lolos; efek: PIN diterbitkan (lihat capability `order-handover-pin`) dan job `OUT_FOR_DELIVERY_OVERDUE` dijadwalkan.
**FRD**: T10, SEL-ORD-03

#### Scenario: Dispatch di toko
- **WHEN** penjual berada 40 m dari titik toko (radius efektif 3000 m) dengan integrity valid
- **THEN** status `OUT_FOR_DELIVERY`, `dispatched_at` terisi, PIN terbit ke pembeli
- **E2E**: order-lifecycle-handover-C01 (playwright; api)

#### Scenario: GPS palsu
- **WHEN** `gps.is_mock=true` pada `dispatch`
- **THEN** `403` `MOCK_LOCATION_DETECTED` "Matikan aplikasi lokasi palsu." dan status tetap `PREPARING`
- **E2E**: order-lifecycle-handover-N03 (playwright; api)

### Requirement: T13 Pembeli batal saat pengantaran
Sistem SHALL mengizinkan `OUT_FOR_DELIVERY → CANCELLED_BY_BUYER` oleh pembeli hanya bila penjual belum tiba (jarak penjual–titik antar lebih dari `cancel_during_delivery_min_seller_distance_m` = 300 m `[DERIVED]`) atau atas kesepakatan; alasan wajib; strike ringan.
**FRD**: T13

#### Scenario: Penjual masih jauh
- **WHEN** posisi terakhir penjual 850 m dari titik antar dan pembeli membatalkan dengan alasan `TOO_LONG`
- **THEN** status `CANCELLED_BY_BUYER` dan strike ringan diminta
- **E2E**: order-lifecycle-handover-E01 (playwright; api)

#### Scenario: Penjual sudah dekat
- **WHEN** penjual 120 m dari titik antar
- **THEN** `409` `INVALID_STATE_TRANSITION` "Penjual sudah dekat, gunakan komplain saat serah-terima." dan status tidak berubah
- **E2E**: order-lifecycle-handover-N05 (playwright; api)

### Requirement: T15 Pesanan selesai
Sistem SHALL mengubah `DELIVERED_PAID → COMPLETED` oleh `SYSTEM` setelah `complaint_window_hours` atau oleh pembeli lewat konfirmasi, menghitung rating dan statistik penjual.
**FRD**: T15

#### Scenario: Konfirmasi pembeli lebih awal
- **WHEN** pembeli memanggil `confirm-received` pada pesanan `DELIVERED_PAID`
- **THEN** status `COMPLETED`, `completed_at` terisi, job `COMPLETE_ORDER` dilewati
- **E2E**: order-lifecycle-handover-C02 (maestro; android)

#### Scenario: Jendela habis
- **WHEN** `Clock` melewati `complaint_deadline_at` (`complaint_window_hours`=24) tanpa sengketa
- **THEN** `COMPLETED` oleh `SYSTEM`
- **E2E**: order-lifecycle-handover-E02 (playwright; api)

### Requirement: Reservasi stok saat diterima
Sistem SHALL mengurangi stok atomik saat T2 dengan `UPDATE products SET stock = stock - $qty WHERE id=$id AND stock >= $qty`, melewati produk `track_stock=false`, dan mengembalikan stok hanya bila `order_items.stock_deducted=true`.
**FRD**: §3.4, G7

#### Scenario: Stok terakhir diperebutkan
- **WHEN** dua pesanan masing-masing qty 1 untuk produk stok 1 diterima bersamaan oleh penjual yang sama
- **THEN** tepat satu `ACCEPTED`, yang lain `409` `INSUFFICIENT_STOCK`; stok akhir 0 (tidak negatif)
- **E2E**: order-lifecycle-handover-E03 (playwright; api)

#### Scenario: Produk tanpa stok terlacak
- **WHEN** pesanan berisi produk `track_stock=false` diterima lalu dibatalkan
- **THEN** stok tidak berubah di kedua langkah
- **E2E**: order-lifecycle-handover-E01 (playwright; api)

### Requirement: Otorisasi aksi pesanan per peran
Sistem MUST menolak aksi pesanan oleh peran atau pemilik yang salah: token `BUYER` ke `/seller/*` atau sebaliknya `403` `FORBIDDEN_ROLE` "Anda tidak berhak mengakses ini."; objek milik pihak lain `404` `NOT_FOUND` "Data tidak ditemukan."
**FRD**: G1, §2.2

#### Scenario: Token pembeli di endpoint penjual
- **WHEN** token `aud=daridanke-buyer` memanggil `POST /seller/orders/{id}/accept`
- **THEN** `403` `FORBIDDEN_ROLE` dan status tidak berubah
- **E2E**: order-lifecycle-handover-M02 (playwright; api)

#### Scenario: IDOR
- **WHEN** penjual B menerima pesanan toko A, atau pembeli A membaca pesanan pembeli B
- **THEN** `404` `NOT_FOUND` untuk keduanya
- **E2E**: order-lifecycle-handover-M01 (playwright; api)

### Requirement: Input aksi pesanan divalidasi
Sistem MUST menolak body tak valid (field tak dikenal, `version` bukan integer, `reason_text` lebih dari batas) dengan `400` `VALIDATION_ERROR` tanpa mengubah state.
**FRD**: G1, SEC-30

#### Scenario: Field tak dikenal
- **WHEN** `POST /seller/orders/{id}/reject` memuat field `foo`
- **THEN** `400` `VALIDATION_ERROR` dengan `details[]` dan tidak ada perubahan
- **E2E**: order-lifecycle-handover-N05 (playwright; api)
