## ADDED Requirements

### Requirement: Pembuatan pesanan idempoten
**FRD**: BUY-CHK-02
Sistem SHALL menerima `POST /buyer/orders` hanya dengan header `Idempotency-Key` (UUID) dan `payment_method=COD`, mengulang seluruh validasi T1, menghitung ulang total (toleransi 0), dan mengembalikan 201 berisi `order_id`, `order_code` (`DDK-YYYYMMDD-XXXX` acak), `PENDING_SELLER`, `expires_at`. Kunci sama dan payload sama SHALL mengembalikan 200 dengan `Idempotent-Replay: true`; payload beda `IDEMPOTENCY_KEY_REUSED`.

#### Scenario: Buat pesanan di APK
- **WHEN** pembeli menekan "Pesan" di layar checkout
- **THEN** layar status menampilkan hitung mundur dan tombol Batalkan
- **E2E**: cart-checkout-cod-C02 (maestro; android)

#### Scenario: Buat pesanan via API
- **WHEN** pembeli mengirim order dengan quote valid
- **THEN** 201, `status=PENDING_SELLER`, `order_code` berformat `DDK-` tanggal UTC `-` 4 karakter hex, dan `order_status_history` memuat satu baris awal
- **E2E**: cart-checkout-cod-C04 (playwright; api)

#### Scenario: Kirim ulang kunci sama
- **WHEN** klien mengirim ulang kunci dan payload yang sama
- **THEN** 200 dengan order yang sama dan `Idempotent-Replay: true`, tanpa order baru
- **E2E**: cart-checkout-cod-C05 (playwright; api)

#### Scenario: Kunci sama payload beda
- **WHEN** klien memakai kunci sama dengan `quote_id` berbeda
- **THEN** 422 `IDEMPOTENCY_KEY_REUSED` "Kunci idempotensi sudah dipakai untuk permintaan lain." dan tidak ada order baru
- **E2E**: cart-checkout-cod-N11 (playwright; api)

#### Scenario: Tanpa kunci
- **WHEN** klien tidak mengirim `Idempotency-Key`
- **THEN** 400 `VALIDATION_ERROR` "Idempotency-Key wajib diisi." dan tidak ada order
- **E2E**: cart-checkout-cod-N14 (playwright; api)

#### Scenario: Dua permintaan serentak
- **WHEN** dua permintaan identik dikirim bersamaan
- **THEN** tepat satu order dibuat dan permintaan lain mendapat respons order yang sama
- **E2E**: cart-checkout-cod-E01 (playwright; api)

#### Scenario: Harga berubah sejak quote
- **WHEN** penjual mengubah harga setelah quote
- **THEN** 409 `PRICE_CHANGED` "Harga berubah. Periksa kembali pesanan Anda." dengan quote baru, dan tidak ada order
- **E2E**: cart-checkout-cod-N07 (playwright; api)

#### Scenario: Toko tutup mendadak
- **WHEN** toko ditutup antara quote dan order
- **THEN** 409 `STORE_CLOSED` "Toko sedang tutup." dan tidak ada order
- **E2E**: cart-checkout-cod-N03 (playwright; api)

### Requirement: Guard transisi T1
**FRD**: T1
Sistem SHALL membuat `PENDING_SELLER` hanya bila toko aktif, buka, dan terverifikasi; semua item aktif dengan stok ≥ qty (stok divalidasi tidak dikunci); subtotal ≥ min order; total ≤ batas COD tier; akun tidak diblacklist atau disuspend; integritas GPS lolos. Pelanggaran SHALL ditolak tanpa mengubah state.

#### Scenario: Stok kurang
- **WHEN** qty melebihi stok produk `track_stock=true`
- **THEN** 409 `INSUFFICIENT_STOCK` "Stok tidak mencukupi." dan tidak ada order
- **E2E**: cart-checkout-cod-N08 (playwright; api)

#### Scenario: Item nonaktif
- **WHEN** salah satu item `INACTIVE` atau dihapus
- **THEN** 409 `ITEM_UNAVAILABLE` "Ada produk yang tidak tersedia." [DERIVED code] dan tidak ada order
- **E2E**: cart-checkout-cod-N09 (playwright; api)

#### Scenario: Akun blacklist
- **WHEN** akun berstatus `BLACKLISTED` mengirim order
- **THEN** 403 `ACCOUNT_BLACKLISTED` "Akun Anda diblokir." dan tidak ada order
- **E2E**: cart-checkout-cod-M05 (playwright; api)

#### Scenario: Mock location
- **WHEN** `gps.is_mock=true` dengan `mock_gps_policy=BLOCK`
- **THEN** 403 `MOCK_LOCATION_DETECTED` "Matikan aplikasi lokasi palsu." dan tidak ada order
- **E2E**: cart-checkout-cod-M06 (playwright; api)

### Requirement: Efek samping T1 dalam satu transaksi
**FRD**: T1
Sistem SHALL dalam satu transaksi: menyalin snapshot nama, satuan, harga, ongkir, alamat, titik antar, titik GPS, titik dan radius toko ke order; membuat `jobs(AUTO_CANCEL_SELLER_TIMEOUT)` sesuai `seller_response_timeout_sec` beserta `SELLER_REMINDER_1/2`; membuat baris `notification_outbox` WA dan FCM untuk penjual; dan mengosongkan item keranjang terkait. Pesanan memiliki `short_code` unik untuk deep link.

#### Scenario: Efek samping lengkap
- **WHEN** order berhasil dibuat
- **THEN** order memuat snapshot, satu job timeout (`expires_at` = waktu + `seller_response_timeout_sec`), dua job pengingat, baris outbox WHATSAPP dan FCM berstatus `QUEUED`, dan keranjang kosong
- **E2E**: cart-checkout-cod-C09 (playwright; api)

#### Scenario: Catatan berisi HTML
- **WHEN** `buyer_note` berisi `<script>` dan panjang 201 karakter
- **THEN** panjang > 200 ditolak 400 `VALIDATION_ERROR` "Catatan maksimal 200 karakter."; catatan ≤ 200 disimpan dengan karakter kontrol dibuang
- **E2E**: cart-checkout-cod-E07 (playwright; api)

#### Scenario: Lebih dari 30 baris
- **WHEN** keranjang berisi 31 baris produk
- **THEN** 400 `VALIDATION_ERROR` "Maksimal 30 jenis produk per pesanan." dan tidak ada order
- **E2E**: cart-checkout-cod-E05 (playwright; api)

### Requirement: Batas COD dan batas order
**FRD**: BUY-CHK-02
Sistem SHALL menolak total di atas batas tier pembeli (`cod_max_amount_new_buyer` untuk `NEW`, `cod_max_amount_trusted` untuk `TRUSTED`; tier `REGULAR` lihat design.md `[VERIFY]`) dengan `COD_LIMIT_EXCEEDED`, menolak pembeli dengan `cod_blocked_until` di masa depan dengan `COD_BLOCKED`, dan membatasi `max_active_orders_per_buyer` aktif serta `max_orders_per_buyer_per_day` dengan `ORDER_LIMIT`, serta 3 order/menit.

#### Scenario: Melebihi batas pembeli baru
- **WHEN** pembeli tier `NEW` memesan total 200.000
- **THEN** 422 `COD_LIMIT_EXCEEDED` "Total melebihi batas COD akun Anda (Rp 150.000)." dan tidak ada order
- **E2E**: cart-checkout-cod-N04 (playwright; api)

#### Scenario: Tier TRUSTED
- **WHEN** pembeli `TRUSTED` memesan total 500.000
- **THEN** 201 dibuat
- **E2E**: cart-checkout-cod-C10 (playwright; api)

#### Scenario: COD diblokir
- **WHEN** `cod_blocked_until` masih di masa depan
- **THEN** 403 `COD_BLOCKED` "COD Anda diblokir sementara." dan tidak ada order
- **E2E**: cart-checkout-cod-N05 (playwright; api)

#### Scenario: Order aktif melebihi batas
- **WHEN** pembeli sudah punya 3 order aktif
- **THEN** 429 `ORDER_LIMIT` "Batas pesanan aktif tercapai." dengan `Retry-After` dan tidak ada order
- **E2E**: cart-checkout-cod-N10 (playwright; api)

#### Scenario: Batas harian
- **WHEN** pembeli sudah membuat 10 order hari ini
- **THEN** 429 `ORDER_LIMIT` "Batas pesanan harian tercapai." dan tidak ada order
- **E2E**: cart-checkout-cod-E03 (playwright; api)

### Requirement: Rincian COD di layar checkout
**FRD**: BUY-CHK-03
App SHALL menampilkan "Siapkan uang pas Rp X" sesuai `total_amount`, peringatan keselamatan, dan catatan bahwa PIN diberikan hanya setelah barang diperiksa dan dibayar.

#### Scenario: Teks COD
- **WHEN** pembeli membuka layar ringkasan checkout dengan total 30.000
- **THEN** teks "Siapkan uang pas Rp 30.000" dan peringatan PIN tampil
- **E2E**: cart-checkout-cod-C02 (maestro; android)

### Requirement: Akses pembuatan pesanan hanya pembeli
**FRD**: §2.2
Sistem SHALL membatasi `/buyer/checkout/*` dan `/buyer/orders` (POST) untuk `BUYER`; token `SELLER` ditolak `FORBIDDEN_ROLE`; teks id-ID.

#### Scenario: Token penjual membuat order
- **WHEN** token `SELLER` memanggil `POST /buyer/orders`
- **THEN** 403 `FORBIDDEN_ROLE` "Anda tidak memiliki akses." dan tidak ada order
- **E2E**: cart-checkout-cod-N15 (playwright; api)
