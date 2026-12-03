## ADDED Requirements

### Requirement: Outbox transaksional
Sistem SHALL menulis baris `notification_outbox` (channel `WHATSAPP`/`FCM`/`SMS`) dalam transaksi yang sama dengan perubahan status order dan mengirimnya lewat worker dengan status `QUEUED → SENDING → SENT → DELIVERED/READ` atau `FAILED`, retry hingga 8 kali.
**FRD**: SYS-02, G8

#### Scenario: Pesanan baru memicu dua kanal
- **WHEN** pembeli membuat pesanan baru (T1)
- **THEN** dua baris outbox (`WHATSAPP` template `order_baru_penjual` dan `FCM`) tersimpan bersama order; setelah worker berjalan keduanya `SENT` dan memuat `provider_message_id`
- **E2E**: notifications-worker-C01 (playwright; api)

#### Scenario: Rollback ikut
- **WHEN** transaksi order gagal setelah penulisan outbox
- **THEN** tidak ada baris outbox tersisa untuk order itu
- **E2E**: notifications-worker-E05 (playwright; api)

### Requirement: Klien WhatsApp Cloud API
Sistem SHALL mengirim pesan template lewat `POST /{phone_number_id}/messages` dengan template terdaftar dan mencatat `provider_message_id`, kode error, dan waktu; OTP memakai template kategori Authentication.
**FRD**: SYS-02, §1.4 WhatsApp

#### Scenario: Kirim sukses
- **WHEN** worker mengirim `order_baru_penjual` ke nomor penjual terverifikasi (stub Meta merespons id `wamid.X`)
- **THEN** baris outbox `SENT`, `provider_message_id='wamid.X'`, `sent_at` terisi
- **E2E**: notifications-worker-C01 (playwright; api)

#### Scenario: Provider menolak
- **WHEN** stub Meta merespons error `131026`
- **THEN** baris `FAILED` dengan `error_code='131026'`, `attempts` +1, `next_attempt_at` dijadwal ulang
- **E2E**: notifications-worker-E05 (playwright; api)

### Requirement: Template standar dan isi aman
Sistem SHALL menyediakan template `order_baru_penjual`, `pengingat_pesanan`, `pesanan_dibatalkan_penjual`, `otp_verifikasi`, `toko_disetujui`, `toko_ditolak`, `komplain_baru_penjual`, `keputusan_sengketa` dan MUST tidak memuat PIN, token, atau nomor pembeli di parameter manapun.
**FRD**: SYS-02

#### Scenario: Isi order baru
- **WHEN** template `order_baru_penjual` dirender untuk pesanan 3 item, total 30000, jarak 1,2 km
- **THEN** teks memuat kode pesanan, jumlah item 3, "total tunai Rp30.000", jarak 1,2 km, tautan `https://app.daridanke.id/o/{short_code}`, dan batas respons; tidak memuat PIN atau nomor pembeli
- **E2E**: notifications-worker-M03 (playwright; api)

### Requirement: Verifikasi webhook GET
Sistem SHALL membalas `GET /webhooks/whatsapp` dengan `hub.challenge` bila `hub.verify_token` cocok secret, dan menolak selainnya.
**FRD**: §6.8, SYS-02

#### Scenario: Token salah
- **WHEN** `hub.verify_token` tidak cocok
- **THEN** `403` `FORBIDDEN_ROLE` "Verifikasi webhook gagal." dan tidak ada challenge dikembalikan
- **E2E**: notifications-worker-N02 (playwright; api)

### Requirement: Webhook POST bertanda tangan dan idempoten
Sistem SHALL menerima `POST /webhooks/whatsapp` hanya dengan `X-Hub-Signature-256: sha256=<hmac>` valid (HMAC-SHA256 raw body dengan `WA_APP_SECRET`, perbandingan constant-time), membalas 200 dalam kurang dari 2 detik, memproses lanjut asinkron, dan idempoten atas `message.id`+`status`.
**FRD**: §6.8, SYS-02

#### Scenario: Status delivered
- **WHEN** webhook valid melaporkan `statuses[]` `{id:'wamid.X', status:'delivered'}`
- **THEN** baris outbox `DELIVERED` dengan `delivered_at`, dan log admin menampilkan status itu
- **E2E**: notifications-worker-C01 (playwright; api)

#### Scenario: Tanda tangan salah
- **WHEN** signature tidak cocok atau header hilang
- **THEN** `401` `UNAUTHENTICATED` "Tanda tangan tidak valid." dan tidak ada baris outbox berubah
- **E2E**: notifications-worker-N01 (playwright; api)

#### Scenario: Replay
- **WHEN** payload valid yang sama dikirim dua kali
- **THEN** update hanya terjadi sekali; respons kedua juga 200
- **E2E**: notifications-worker-E01 (playwright; api)

### Requirement: Pesan masuk tidak memicu aksi bisnis
Sistem MUST membalas pesan masuk penjual dengan template bantuan "Buka aplikasi untuk menindaklanjuti" + tautan, menandai opt-out pada `STOP`, dan tidak menjalankan aksi bisnis (mis. "1 = Terima") dari isi pesan.
**FRD**: §6.8, SYS-02

#### Scenario: Balasan "1"
- **WHEN** penjual membalas "1" pada pesanan `PENDING_SELLER`
- **THEN** pesanan tetap `PENDING_SELLER`, pesan bantuan terkirim
- **E2E**: notifications-worker-N04 (playwright; api)

#### Scenario: STOP
- **WHEN** nomor mengirim "STOP"
- **THEN** nomor ditandai opt-out dan pesan non-autentikasi berikutnya ke nomor itu `CANCELLED`; template OTP tetap boleh
- **E2E**: notifications-worker-E04 (playwright; api)

#### Scenario: Perintah menyamar
- **WHEN** pesan masuk berisi teks "ACCEPT DDK-20261202-7F3A" dengan signature valid
- **THEN** tidak ada perubahan status order
- **E2E**: notifications-worker-M02 (playwright; api)

### Requirement: Push FCM dan kontrak alarm penjual
Sistem SHALL mengirim FCM paralel dengan WA; untuk pesanan baru ke penjual payload memakai channel `new_order_alarm` dengan prioritas tinggi dan suara berulang, memuat hanya `{order_id,status,version}`; token FCM didaftarkan lewat `PUT /buyer/devices/fcm` dan `PUT /seller/devices/fcm`.
**FRD**: G8, §6.5, §6.6, SEL-ORD-01 (sisi kanal)

#### Scenario: Payload alarm
- **WHEN** pesanan baru dibuat dan stub FCM menerima pesan
- **THEN** payload `android.notification.channel_id='new_order_alarm'`, `priority='high'`, data hanya `order_id,status,version`
- **E2E**: notifications-worker-C01 (playwright; api)

#### Scenario: Token tidak valid
- **WHEN** `PUT /seller/devices/fcm` dikirim `fcm_token` kosong
- **THEN** `400` `VALIDATION_ERROR` "Token FCM tidak valid." dan token lama tidak berubah
- **E2E**: notifications-worker-N03 (playwright; api)

### Requirement: Web Push penjual
Sistem SHALL menerima `POST /seller/web-push/subscribe` dan mengirim Web Push ke Web Seller untuk pesanan baru, dengan suara di dalam tab.
**FRD**: §6.6, §4.2 (paritas Web)

#### Scenario: Langganan
- **WHEN** penjual web mengirim langganan valid lalu pesanan baru tiba
- **THEN** outbox memuat entri web-push untuk langganan itu dan status `SENT`
- **E2E**: notifications-worker-C01 (playwright; api)

### Requirement: Deep link pesanan wajib login
Sistem SHALL melayani `GET /o/{short_code}` dengan mengalihkan ke login lalu detail pesanan, tanpa membawa token, dan menolak pesanan milik orang lain.
**FRD**: G10

#### Scenario: Belum login
- **WHEN** penjual membuka `https://app.daridanke.id/o/AbC123` tanpa sesi
- **THEN** diarahkan ke `/seller/login` lalu setelah login ke detail pesanan itu
- **E2E**: notifications-worker-C05 (playwright; web)

#### Scenario: Pesanan toko lain
- **WHEN** penjual B login dari tautan pesanan toko A, atau tautan membawa `?token=...`
- **THEN** `404` "Pesanan tidak ditemukan." dan parameter token diabaikan
- **E2E**: notifications-worker-M05 (playwright; web)

### Requirement: Preferensi WA pembeli
Sistem SHALL mengirim WA ke pembeli hanya bila `buyer_profiles.wa_notify=true`; FCM tetap kanal utama.
**FRD**: SYS-02

#### Scenario: WA nonaktif
- **WHEN** `wa_notify=false` dan pesanan pembeli menjadi `ACCEPTED`
- **THEN** hanya baris `FCM` dibuat, tidak ada `WHATSAPP`
- **E2E**: notifications-worker-E06 (playwright; api)

### Requirement: Degradasi saat WhatsApp mati
Sistem SHALL tetap mengirim FCM, menjadwal ulang WA dengan backoff, dan memberi sinyal ke admin ketika rasio gagal WA tinggi, tanpa memblokir transaksi order.
**FRD**: G8, §7.7 (runbook WA down)

#### Scenario: Provider WA 100 persen gagal
- **WHEN** stub Meta mengembalikan 500 untuk semua kiriman
- **THEN** pesanan tetap dibuat, FCM `SENT`, WA `FAILED` dengan retry terjadwal, metrik rasio gagal WA naik
- **E2E**: notifications-worker-E05 (playwright; api)

### Requirement: Log notifikasi dan kirim ulang admin
Sistem SHALL menyediakan `/admin/notifications` dan `/admin/notifications/{id}/retry` untuk `SUPPORT_VIEWER` (baca), `OPS_ADMIN`, `DISPUTE_MEDIATOR`, `SUPER_ADMIN`, dengan filter order/nomor/status dan indikator kesehatan gateway; retry hanya `OPS_ADMIN` ke atas.
**FRD**: ADM-WA-01, §6.7

#### Scenario: Filter dan retry
- **WHEN** `OPS_ADMIN` memfilter status `FAILED` dan menekan "Kirim ulang"
- **THEN** baris kembali `QUEUED`, `attempts` direset sesuai kebijakan, dan terkirim pada siklus worker berikutnya
- **E2E**: notifications-worker-C02 (playwright; web)

#### Scenario: Penonton tidak bisa retry
- **WHEN** `SUPPORT_VIEWER` membuka halaman atau memanggil retry
- **THEN** tombol tidak tampil; API `403` `FORBIDDEN_ROLE`; seller yang membuka `/admin/notifications` langsung ditolak
- **E2E**: notifications-worker-M04 (playwright; web)

### Requirement: Kelola template WA
Sistem SHALL menyediakan `/admin/wa-templates` (nama, bahasa, kategori, variabel `{{1}}…`, status Meta, pratinjau, uji kirim ke nomor admin) untuk `OPS_ADMIN` dan `SUPER_ADMIN`, dengan validasi jumlah variabel dan perubahan tercatat di `admin_audit_logs`.
**FRD**: ADM-CFG-02

#### Scenario: Ubah dan uji kirim
- **WHEN** `OPS_ADMIN` mengubah body `pengingat_pesanan` dan menekan "Uji kirim"
- **THEN** pratinjau menampilkan variabel terisi contoh, pesan uji `SENT` ke nomor admin, audit log bertambah
- **E2E**: notifications-worker-C03 (playwright; web)

#### Scenario: Variabel tidak cocok
- **WHEN** body memakai `{{9}}` sedangkan `variables` hanya 7
- **THEN** `400` `VALIDATION_ERROR` "Variabel template tidak sesuai." dan template tidak berubah
- **E2E**: notifications-worker-N03 (playwright; api)

### Requirement: Otorisasi endpoint notifikasi
Sistem MUST menolak token `BUYER`/`SELLER` pada `/admin/*` dengan `403` `FORBIDDEN_ROLE` dan semua teks pesan serta UI memakai id-ID.
**FRD**: ADM-WA-01, ADM-CFG-02, §2.2

#### Scenario: Token pembeli
- **WHEN** token pembeli memanggil `GET /admin/notifications`
- **THEN** `403` `FORBIDDEN_ROLE` "Anda tidak berhak mengakses ini."
- **E2E**: notifications-worker-M01 (playwright; api)
