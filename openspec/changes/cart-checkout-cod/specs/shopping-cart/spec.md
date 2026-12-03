## ADDED Requirements

### Requirement: Keranjang satu toko di server
**FRD**: BUY-CART-01
Sistem SHALL menyimpan keranjang pembeli di server (satu keranjang satu toko) dengan qty 1–99 atau `max_qty_per_order`, kelipatan `qty_step` (mis. 0,5 untuk `kg`, `NUMERIC(10,3)`), harga selalu dihitung ulang server, dan item tidak tersedia ditandai serta diblokir saat checkout. Menambah item dari toko lain tanpa `replace_cart=true` SHALL ditolak `CART_STORE_MISMATCH` [DERIVED]; dengan flag, keranjang lama dikosongkan.

#### Scenario: Tambah ke keranjang di APK
- **WHEN** pembeli menambah produk dari detail dan membuka keranjang
- **THEN** item, qty, dan subtotal hasil server tampil
- **E2E**: cart-checkout-cod-C01 (maestro; android)

#### Scenario: Ganti keranjang
- **WHEN** pembeli menambah item toko lain dan mengonfirmasi dialog "Ganti keranjang?" (`replace_cart=true`)
- **THEN** keranjang berisi hanya item toko baru
- **E2E**: cart-checkout-cod-C07 (playwright; api)

#### Scenario: Toko berbeda tanpa konfirmasi
- **WHEN** klien menambah item toko lain tanpa `replace_cart`
- **THEN** 409 `CART_STORE_MISMATCH` "Keranjang berisi produk dari toko lain." dan keranjang tidak berubah
- **E2E**: cart-checkout-cod-N13 (playwright; api)

#### Scenario: Qty kg 1,5
- **WHEN** pembeli menambah 1,5 kg produk `qty_step=0.5` seharga 18.000
- **THEN** `line_total` 27.000
- **E2E**: cart-checkout-cod-C08 (playwright; api)

#### Scenario: Qty tidak valid
- **WHEN** klien mengirim qty 100, 0,3 pada `qty_step=0.5`, atau lewat `max_qty_per_order`
- **THEN** 400 `VALIDATION_ERROR` "Jumlah tidak valid." dan keranjang tidak berubah
- **E2E**: cart-checkout-cod-N12 (playwright; api)

#### Scenario: Keranjang lintas sesi
- **WHEN** pembeli login di perangkat lain
- **THEN** keranjang yang sama tampil
- **E2E**: cart-checkout-cod-E06 (playwright; api)

### Requirement: Akses dan kepemilikan keranjang
**FRD**: §2.2
Sistem SHALL membatasi `/buyer/cart*` untuk `BUYER` pemilik keranjang, menolak token lain dengan `FORBIDDEN_ROLE`, dan menolak field harga dari klien (`deny_unknown_fields`). Teks id-ID.

#### Scenario: Token penjual
- **WHEN** token `SELLER` memanggil `GET /buyer/cart`
- **THEN** 403 `FORBIDDEN_ROLE` "Anda tidak memiliki akses." tanpa data
- **E2E**: cart-checkout-cod-M01 (playwright; api)

#### Scenario: Harga dari klien
- **WHEN** klien menyertakan `unit_price` pada item keranjang
- **THEN** 400 `VALIDATION_ERROR` "Field tidak dikenal." dan keranjang tidak berubah
- **E2E**: cart-checkout-cod-M02 (playwright; api)
