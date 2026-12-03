## ADDED Requirements

### Requirement: Penerbitan PIN serah-terima
Sistem SHALL membuat PIN 6 digit dengan CSPRNG pada T10, menyimpan `pin_hash` (argon2id) dan `pin_encrypted` (AES-GCM) di `order_handovers`, berlaku `out_for_delivery_max_min` menit, dan hanya menampilkannya ke pembeli.
**FRD**: §3.5, G2, SEC-23

#### Scenario: PIN terbit saat dispatch
- **WHEN** penjual melakukan `dispatch` yang valid (`out_for_delivery_max_min`=180)
- **THEN** satu baris `order_handovers` dibuat dengan `expires_at = dispatched_at + 180 menit`, `attempts=0`, dan tidak ada PIN di respons penjual
- **E2E**: order-lifecycle-handover-C01 (playwright; api)

#### Scenario: Pembeli mengambil PIN
- **WHEN** pembeli memanggil `GET /buyer/orders/{id}/handover` saat `OUT_FOR_DELIVERY`
- **THEN** respons `200` memuat `pin`, `qr_payload`, `expires_at`, `warning` "Jangan berikan PIN sebelum barang diperiksa & dibayar."
- **E2E**: order-lifecycle-handover-C02 (maestro; android)

#### Scenario: Status bukan OUT_FOR_DELIVERY
- **WHEN** pembeli memanggil endpoint handover pada pesanan `PREPARING`
- **THEN** `409` `INVALID_STATE_TRANSITION` dan tidak ada PIN terbuka
- **E2E**: order-lifecycle-handover-N01 (playwright; api)

### Requirement: PIN tidak pernah sampai ke penjual atau kanal luar
Sistem MUST tidak memuat PIN di respons API penjual, pesan WhatsApp, FCM payload, outbox `params`, atau log.
**FRD**: §3.5, SEC-23, SEC-41

#### Scenario: Penjual mencoba membaca PIN
- **WHEN** token penjual memanggil `GET /buyer/orders/{id}/handover`
- **THEN** `403` `FORBIDDEN_ROLE`; semua respons `/seller/orders/{id}` tidak memuat field `pin*`; baris `notification_outbox` pesanan itu tidak memuat PIN
- **E2E**: order-lifecycle-handover-M03 (playwright; api)

### Requirement: T11 Serah-terima dengan PIN dan GPS
Sistem SHALL mengubah `OUT_FOR_DELIVERY → DELIVERED_PAID` oleh penjual bila PIN benar, belum kedaluwarsa, GPS penjual ≤ `handover_max_distance_m` (50–500 m, default 150) dari `delivery_point` (atau `override_reason` + foto), dan integrity lolos; jadwalkan `COMPLETE_ORDER` pada `now + complaint_window_hours`.
**FRD**: T11, SEL-ORD-04

#### Scenario: PIN benar dan dekat
- **WHEN** penjual mengirim PIN benar dari jarak 60 m dengan `accuracy_m=6`
- **THEN** status `DELIVERED_PAID`, `delivered_at` dan `seller_distance_m=60` tersimpan, `complaint_deadline_at = delivered_at + 24 jam`
- **E2E**: order-lifecycle-handover-C01 (playwright; api)

#### Scenario: Terlalu jauh
- **WHEN** penjual 310 m dari titik antar tanpa `override_reason`
- **THEN** `422` `OUT_OF_RANGE` "Anda terlalu jauh dari titik antar (310 m)." dan status tetap `OUT_FOR_DELIVERY`
- **E2E**: order-lifecycle-handover-N03 (playwright; api)

#### Scenario: Override dengan foto
- **WHEN** penjual 310 m dengan `override_reason` dan `photo_media_id` terverifikasi
- **THEN** `DELIVERED_PAID` dan `override_reason`, foto tersimpan sebagai bukti
- **E2E**: order-lifecycle-handover-E04 (playwright; api)

### Requirement: Lockout percobaan PIN
Sistem SHALL menolak PIN salah dengan `422` `PIN_INVALID` "PIN salah. Sisa percobaan: N", dan setelah 5 percobaan salah mengunci 30 menit (`423` `PIN_LOCKED` "Terlalu banyak percobaan. Coba lagi 30 menit.") serta menandai admin.
**FRD**: §3.5, §6.10

#### Scenario: Percobaan kelima
- **WHEN** penjual mengirim 5 PIN salah berturut-turut
- **THEN** empat respons pertama `422` `PIN_INVALID` dengan `attempts_left` 4,3,2,1 dan yang kelima menghasilkan kunci; percobaan ke-6 dengan PIN benar tetap `423` `PIN_LOCKED`; flag admin tercatat
- **E2E**: order-lifecycle-handover-N02 (playwright; api)

### Requirement: Kedaluwarsa dan penerbitan ulang PIN
Sistem SHALL menolak PIN kedaluwarsa dengan `410` `PIN_EXPIRED` "PIN sudah kedaluwarsa." dan mengizinkan `POST /seller/orders/{id}/handover/reissue` dengan `reason` wajib; PIN lama tidak berlaku, pembeli diberi notifikasi, `reissue_count` bertambah.
**FRD**: §3.5

#### Scenario: Reissue
- **WHEN** `Clock` melewati `expires_at`, penjual mengirim PIN lama lalu memanggil reissue dengan `reason`
- **THEN** PIN lama `410` `PIN_EXPIRED`; reissue `204`; PIN baru tampil ke pembeli; PIN lama tetap ditolak
- **E2E**: order-lifecycle-handover-E04 (playwright; api)

#### Scenario: Reissue tanpa alasan
- **WHEN** `reason` kosong
- **THEN** `400` `VALIDATION_ERROR` dan PIN lama tidak berubah
- **E2E**: order-lifecycle-handover-N05 (playwright; api)

### Requirement: Alternatif QR
Sistem SHALL menyediakan `qr_payload` yang bila dipindai penjual menghasilkan verifikasi identik dengan input PIN manual.
**FRD**: §3.5 (poin 7)

#### Scenario: Scan QR
- **WHEN** penjual memindai QR dari layar pembeli dan mengirimnya ke `deliver`
- **THEN** hasil sama dengan PIN benar (`DELIVERED_PAID`); QR kedaluwarsa menghasilkan `410` `PIN_EXPIRED`
- **E2E**: order-lifecycle-handover-C03 (maestro; android)

### Requirement: T12 Pengantaran gagal
Sistem SHALL mengubah `OUT_FOR_DELIVERY → DELIVERY_FAILED` oleh penjual bila penjual ≥ `delivery_failed_min_wait_min` (15 menit `[DERIVED]`) menunggu di dalam `handover_max_distance_m`, dengan foto lokasi, catatan, `contact_attempts`; data disimpan di `order_delivery_failures`; strike pembeli diminta bila terverifikasi; pembeli dapat menyanggah (T21, milik `disputes-refunds`).
**FRD**: T12, SEL-ORD-05

#### Scenario: Gagal setelah 16 menit
- **WHEN** penjual berada 80 m dari titik antar, menunggu 16 menit, mengirim foto dan `contact_attempts=2`
- **THEN** status `DELIVERY_FAILED`, `order_delivery_failures` tersimpan dengan `waited_minutes=16`, strike `BUYER_NO_SHOW` diminta, pembeli dinotifikasi
- **E2E**: order-lifecycle-handover-E05 (playwright; api)

#### Scenario: Terlalu cepat
- **WHEN** penjual menekan gagal setelah 10 menit
- **THEN** `422` `DELIVERY_FAILED_TOO_EARLY` "Tunggu minimal 15 menit sebelum menandai gagal." `[DERIVED]` dan status tidak berubah
- **E2E**: order-lifecycle-handover-E05 (playwright; api)

### Requirement: Pembukaan data pembeli setelah diterima
Sistem MUST menyembunyikan nomor pembeli dan memotong alamat dari penjual sebelum `ACCEPTED`; setelah T2 `seller_phone_revealed=true` dan nomor terlihat; tombol hubungi dicatat.
**FRD**: G13, SEC-25

#### Scenario: Sebelum dan sesudah accept
- **WHEN** penjual membaca `GET /seller/orders/{id}` pada `PENDING_SELLER` lalu setelah `ACCEPTED`
- **THEN** pertama tanpa `recipient_phone` dan alamat hanya garis besar; kedua memuat `recipient_phone`
- **E2E**: order-lifecycle-handover-M04 (playwright; api)

### Requirement: Chat order terbatas
Sistem SHALL menyediakan `GET/POST /{buyer|seller}/orders/{id}/messages` dengan `body` 1–300 karakter, hanya antara pembeli dan penjual pesanan itu, setelah `ACCEPTED`, tanpa pertukaran nomor otomatis.
**FRD**: G13

#### Scenario: Kirim pesan
- **WHEN** pembeli mengirim "Pagar warna biru" pada pesanan `PREPARING`
- **THEN** `201` dan penjual melihat pesan itu
- **E2E**: order-lifecycle-handover-C01 (playwright; api)

#### Scenario: Pesan terlalu panjang
- **WHEN** `body` berisi 301 karakter
- **THEN** `400` `VALIDATION_ERROR` dan tidak ada pesan tersimpan
- **E2E**: order-lifecycle-handover-N05 (playwright; api)

### Requirement: Perlindungan penjual dari order tak sah
Sistem MUST tidak meneruskan pesanan dengan `buyer_integrity_ok=false` ke penjual dan MUST menyimpan bukti serah-terima (PIN verified, GPS, waktu, foto) permanen untuk mediasi.
**FRD**: SEC-25

#### Scenario: Bukti tersimpan
- **WHEN** pesanan `DELIVERED_PAID` dibaca oleh admin
- **THEN** `order_handovers` menampilkan `verified_at`, `seller_gps`, `seller_distance_m`; baris tidak dapat dihapus lewat API
- **E2E**: order-lifecycle-handover-M03 (playwright; api)

### Requirement: Otorisasi dan validasi serah-terima
Sistem MUST menolak `deliver`, `delivery-failed`, `reissue` oleh selain penjual pemilik (`403` `FORBIDDEN_ROLE` atau `404` `NOT_FOUND`) dan body tak valid (PIN bukan 6 digit) dengan `400` `VALIDATION_ERROR` tanpa mengubah state atau menambah `attempts`.
**FRD**: §3.5, SEC-30

#### Scenario: PIN format salah
- **WHEN** penjual mengirim `pin="12ab"`
- **THEN** `400` `VALIDATION_ERROR` "PIN harus 6 digit." dan `attempts` tidak bertambah
- **E2E**: order-lifecycle-handover-N02 (playwright; api)

#### Scenario: Pembeli memanggil deliver
- **WHEN** token pembeli memanggil `POST /seller/orders/{id}/deliver`
- **THEN** `403` `FORBIDDEN_ROLE`
- **E2E**: order-lifecycle-handover-M02 (playwright; api)
