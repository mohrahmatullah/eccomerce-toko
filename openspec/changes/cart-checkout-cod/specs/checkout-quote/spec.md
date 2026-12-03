## ADDED Requirements

### Requirement: Alamat antar tersimpan
**FRD**: BUY-CHK-01
Sistem SHALL menyimpan maksimal 10 alamat per pembeli (`label`, penerima, nomor E.164, `address_text` 5–300, patokan, titik) lewat `/buyer/addresses`, hanya milik pembeli.

#### Scenario: Simpan alamat
- **WHEN** pembeli menyimpan alamat valid
- **THEN** alamat muncul di daftar dan dapat dipilih saat checkout
- **E2E**: cart-checkout-cod-C06 (playwright; api)

#### Scenario: Alamat ke-11
- **WHEN** pembeli menambah alamat ke-11
- **THEN** 409 `ALREADY_EXISTS` "Maksimal 10 alamat." [DERIVED code] dan daftar tetap
- **E2E**: cart-checkout-cod-E08 (playwright; api)

#### Scenario: Alamat milik pembeli lain
- **WHEN** pembeli memakai `address_id` milik pembeli lain pada quote
- **THEN** 404 `NOT_FOUND` "Data tidak ditemukan." dan tidak ada quote
- **E2E**: cart-checkout-cod-M07 (playwright; api)

### Requirement: Kuotasi checkout
**FRD**: BUY-CHK-01
Sistem SHALL mengembalikan `POST /buyer/checkout/quote` berisi subtotal, ongkir, total, jarak, estimasi, `cod_limit`, dan `eligibility{eligible,reasons[]}` dengan alasan dari `OUT_OF_RADIUS`, `STORE_CLOSED`, `BELOW_MIN_ORDER`, `COD_LIMIT_EXCEEDED`, `ITEM_UNAVAILABLE`, `COD_BLOCKED`; quote berlaku 300 dtk dan sekali pakai (`GETDEL`).

#### Scenario: Quote layak
- **WHEN** pembeli mengajukan quote dengan alamat dalam radius dan keranjang valid
- **THEN** quote berisi subtotal 27.000, ongkir 3.000, total 30.000, `eligible=true`
- **E2E**: cart-checkout-cod-C03 (playwright; api)

#### Scenario: Di bawah minimum order
- **WHEN** subtotal di bawah `min_order_amount` toko
- **THEN** `eligible=false` dengan alasan `BELOW_MIN_ORDER` dan `POST /buyer/orders` ditolak 422 `BELOW_MIN_ORDER` "Pesanan di bawah minimum order toko."
- **E2E**: cart-checkout-cod-N01 (playwright; api)

#### Scenario: Quote kedaluwarsa
- **WHEN** `quote_id` dipakai setelah 300 dtk
- **THEN** 410 `QUOTE_EXPIRED` "Penawaran sudah kedaluwarsa. Hitung ulang." dan order tidak dibuat
- **E2E**: cart-checkout-cod-N06 (playwright; api)

#### Scenario: Quote dipakai dua kali
- **WHEN** `quote_id` yang sudah dipakai untuk order dipakai lagi
- **THEN** 410 `QUOTE_EXPIRED` dan tidak ada order kedua
- **E2E**: cart-checkout-cod-M04 (playwright; api)

### Requirement: Ongkir dan minimum order dihitung server saat checkout
**FRD**: G3
Sistem SHALL menghitung ongkir dari `compute_delivery_fee(store, distance toko→titik antar)` dan menegakkan `min_order_amount` di server; klien tidak dapat menentukan ongkir atau total.

#### Scenario: Klien mengirim total
- **WHEN** body order memuat `total_amount`
- **THEN** 400 `VALIDATION_ERROR` "Field tidak dikenal." dan tidak ada order
- **E2E**: cart-checkout-cod-M03 (playwright; api)

### Requirement: Titik antar dan GPS dalam radius efektif
**FRD**: §3.6
Sistem SHALL mengecek ulang di quote dan order bahwa koordinat alamat antar dan GPS pembeli keduanya dalam radius efektif toko, dan bila selisih GPS dan alamat melebihi `address_gps_mismatch_m` meminta konfirmasi pin peta (dicatat, bukan blokir).

#### Scenario: GPS dekat, alamat jauh
- **WHEN** GPS pembeli dalam radius tetapi alamat antar di luar radius toko
- **THEN** 422 `OUT_OF_RADIUS` "Alamat antar di luar jangkauan toko." dan tidak ada order
- **E2E**: cart-checkout-cod-E04 (playwright; api)

#### Scenario: GPS di luar radius
- **WHEN** GPS pembeli berada di luar radius efektif toko
- **THEN** 422 `OUT_OF_RADIUS` "Alamat antar di luar jangkauan toko." dan tidak ada order
- **E2E**: cart-checkout-cod-N02 (playwright; api)

#### Scenario: Selisih GPS dan alamat 600 m
- **WHEN** selisih GPS dan alamat 600 m dan klien belum mengonfirmasi pin
- **THEN** quote menandai `address_gps_mismatch=true` dan order ditolak 422 `ADDRESS_CONFIRMATION_REQUIRED` "Konfirmasi titik antar di peta." [DERIVED code]; setelah `confirm_pin=true` order lolos dan peristiwa dicatat di `gps_integrity_events`
- **E2E**: cart-checkout-cod-E02 (playwright; api)
