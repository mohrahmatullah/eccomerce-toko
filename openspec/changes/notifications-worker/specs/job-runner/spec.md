## ADDED Requirements

### Requirement: Runner job berbasis Postgres
Sistem SHALL menjalankan loop worker tiap 5 detik yang memilih `jobs` `status='PENDING'` dengan `run_at <= now()` memakai `FOR UPDATE SKIP LOCKED LIMIT 50`, sehingga satu job diproses tepat satu worker walau ada lebih dari satu instance.
**FRD**: SYS-01

#### Scenario: Dua worker, satu job
- **WHEN** 100 job jatuh tempo dan dua proses worker berjalan bersamaan
- **THEN** setiap job diproses tepat sekali (jumlah eksekusi = 100) dan tidak ada job `RUNNING` yang tersisa
- **E2E**: notifications-worker-E03 (playwright; api)

### Requirement: Handler idempoten
Sistem MUST membuat setiap handler memeriksa status order terkini sebelum bertindak; bila status sudah berubah job ditandai `SKIPPED` tanpa efek samping.
**FRD**: SYS-01

#### Scenario: Pesanan sudah diterima
- **WHEN** job `AUTO_CANCEL_SELLER_TIMEOUT` jatuh tempo tetapi pesanan sudah `ACCEPTED`
- **THEN** job `SKIPPED`, status pesanan tidak berubah, tidak ada notifikasi baru
- **E2E**: notifications-worker-C04 (playwright; api)

### Requirement: Registri tipe job
Sistem SHALL mendaftarkan handler untuk tipe: `AUTO_CANCEL_SELLER_TIMEOUT`, `SELLER_REMINDER_1`, `SELLER_REMINDER_2`, `AUTO_CANCEL_NOT_DISPATCHED`, `OUT_FOR_DELIVERY_OVERDUE`, `COMPLETE_ORDER`, `DISPUTE_SELLER_DEADLINE`, `DISPUTE_ADMIN_SLA_ALERT`, `REFUND_SETTLEMENT_CHECK`, `PURGE_EXPIRED_OTP`, `PURGE_EXPIRED_TOKENS`, `RELEASE_COD_BAN`, `STRIKE_DECAY` serta `FINALIZE_DELIVERY_FAILED` `[DERIVED]`; logika bisnis tiap tipe dimiliki change pemiliknya, runner hanya memanggilnya.
**FRD**: SYS-01

#### Scenario: Tipe tak dikenal
- **WHEN** sebuah job bertipe `UNKNOWN_TYPE` jatuh tempo
- **THEN** job menjadi `FAILED` dengan `last_error='UNKNOWN_JOB_TYPE'`, metrik alert naik, job lain tetap berjalan
- **E2E**: notifications-worker-N05 (playwright; api)

### Requirement: Retry eksponensial dan dead-letter
Sistem SHALL mengulang job gagal dengan jeda eksponensial maksimal 8 kali, lalu menandainya `FAILED` (dead-letter) dan memicu alert.
**FRD**: SYS-01

#### Scenario: Gagal delapan kali
- **WHEN** handler selalu gagal untuk satu job
- **THEN** `attempts` naik sampai 8 dengan `run_at` makin jauh, lalu `status='FAILED'`, `last_error` terisi, metrik `job_failed_total` +1
- **E2E**: notifications-worker-N05 (playwright; api)

### Requirement: Pengecualian adil kegagalan notifikasi platform
Sistem SHALL, bila notifikasi order baru ke penjual berstatus `FAILED` karena sebab platform dan `seller.last_seen` kurang dari 60 detik sebelumnya, memperpanjang timer sekali (+5 menit), memberi tahu admin, dan bila tetap auto-cancel menyetel `cancel_reason=PLATFORM_NOTIFY_FAILURE` tanpa strike penjual.
**FRD**: SYS-01, G8

#### Scenario: Perpanjangan sekali
- **WHEN** WA dan FCM `FAILED` oleh error provider, `last_seen_at` penjual 20 detik lalu, dan `expires_at` tercapai
- **THEN** `expires_at` maju 5 menit sekali, admin menerima notifikasi, pesanan belum dibatalkan; setelah 5 menit tanpa respons `AUTO_CANCELLED` dengan `cancel_reason=PLATFORM_NOTIFY_FAILURE` dan tanpa strike
- **E2E**: notifications-worker-E02 (playwright; api)

#### Scenario: Penjual tidak terlihat
- **WHEN** `last_seen_at` penjual 10 menit lalu
- **THEN** tidak ada perpanjangan; auto-cancel normal dengan strike `SELLER_AUTO_CANCEL`
- **E2E**: notifications-worker-E02 (playwright; api)

### Requirement: Pengingat penjual menit ke-3 dan ke-7
Sistem SHALL menjadwalkan `SELLER_REMINDER_1` dan `SELLER_REMINDER_2` pada menit ke-3 dan ke-7 sejak `PENDING_SELLER` (timeout default 600 detik, `seller_response_timeout_sec`) yang mengirim WA template `pengingat_pesanan` + push selama pesanan masih `PENDING_SELLER`.
**FRD**: §3.7 (Penjual tidak respons), SYS-01

#### Scenario: Dua pengingat lalu timeout
- **WHEN** `Clock` dimajukan 181 detik, 421 detik, lalu 601 detik tanpa respons penjual
- **THEN** pengingat 1 dan 2 masuk outbox (WA+FCM) pada titik pertama dan kedua; pada titik ketiga pesanan `AUTO_CANCELLED`
- **E2E**: notifications-worker-C04 (playwright; api)

#### Scenario: Setelah diterima
- **WHEN** penjual menerima pada menit ke-2
- **THEN** kedua pengingat `SKIPPED` dan tidak ada pesan terkirim
- **E2E**: notifications-worker-C04 (playwright; api)

### Requirement: Waktu dapat dikendalikan untuk uji
Sistem MUST memakai `Clock` trait di worker dan handler sehingga uji dapat memajukan waktu tanpa menunggu nyata; hook uji hanya aktif bila `E2E_TEST_HOOKS=1` `[DERIVED]`.
**FRD**: §7.9 (butir 6)

#### Scenario: Hook mati di produksi
- **WHEN** `POST /__test__/clock/advance` dipanggil pada lingkungan tanpa `E2E_TEST_HOOKS=1`
- **THEN** `404` `NOT_FOUND` "Data tidak ditemukan." dan waktu tidak berubah
- **E2E**: notifications-worker-M04 (playwright; api)

### Requirement: Otorisasi dan validasi pada operasi job
Sistem MUST tidak menyediakan endpoint publik untuk menjalankan atau mengubah job; hanya CLI `jobs:run-once` dan pemicu internal; permintaan dari peran apa pun ke `/admin/jobs` yang tidak ada menghasilkan `404` `NOT_FOUND`.
**FRD**: SYS-01

#### Scenario: Pemanggilan dari token pembeli
- **WHEN** token pembeli memanggil `POST /admin/notifications/{id}/retry`
- **THEN** `403` `FORBIDDEN_ROLE` "Anda tidak berhak mengakses ini." dan outbox tidak berubah
- **E2E**: notifications-worker-M01 (playwright; api)
