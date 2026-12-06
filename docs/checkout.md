# Checkout COD (cart-checkout-cod)

Keranjang server-side, alamat antar, quote, dan pembuatan order COD. Semua angka dihitung ulang server; klien hanya mengirim
`product_id`, `qty`, `address_id`, `quote_id`, dan fix GPS.

## Rute (pembeli saja; token lain `403 FORBIDDEN_ROLE`)
| Rute | Fungsi |
|---|---|
| `GET /buyer/cart` | isi keranjang, harga dan `line_total` hasil server, `all_available` |
| `PUT /buyer/cart/items/{product_id}` | `{qty, note?, replace_cart?}`; qty 0 menghapus; toko lain tanpa `replace_cart` = `409 CART_STORE_MISMATCH` |
| `DELETE /buyer/cart` | kosongkan (204) |
| `GET/POST /buyer/addresses`, `PUT/DELETE /buyer/addresses/{id}` | maks 10 alamat (`409 ALREADY_EXISTS`), hapus = soft delete, milik orang lain 404 |
| `POST /buyer/checkout/quote` | `{address_id \| address_input, gps, confirm_pin?}` + `X-Integrity-Token`; berlaku 300 dtk, sekali pakai |
| `POST /buyer/orders` | `{quote_id, buyer_note?, gps, confirm_pin?}` + `Idempotency-Key` + `X-Integrity-Token`; 201, replay 200 `Idempotent-Replay: true` |

## Aturan
- `qty`: kelipatan `qty_step`, antara `min_qty` dan `min(99, max_qty_per_order)`; disimpan `NUMERIC(8,3)`, dihitung dalam milli-unit (`domain::pricing`), pembulatan setengah ke atas per baris.
- Quote memuat `eligibility{eligible, reasons[]}`: `COD_BLOCKED`, `STORE_CLOSED`, `ITEM_UNAVAILABLE`, `INSUFFICIENT_STOCK`, `OUT_OF_RADIUS` (GPS dan alamat keduanya dalam radius efektif), `BELOW_MIN_ORDER`, `COD_LIMIT_EXCEEDED`. Quote hidup di Redis `quote:{id}`; Redis mati = `503` (gagal tertutup).
- Urutan order: auth+audience, integritas GPS, idempotensi, akun/COD, rate limit 3/menit, batas aktif dan harian (`ORDER_LIMIT` + `Retry-After`), quote `GETDEL`, guard T1, satu transaksi (order, item snapshot, riwayat awal, 3 job timer penjual, outbox WA/FCM/Web Push, keranjang dikosongkan).
- `PRICE_CHANGED`: harga berbeda dari quote; `error.details[0]` berisi `field=quote_id` dan `issue=<quote baru>` yang dapat langsung dipakai.
- Selisih GPS-alamat > `address_gps_mismatch_m`: `ADDRESS_CONFIRMATION_REQUIRED` sampai `confirm_pin=true`; dicatat di `gps_integrity_events` (`ADDRESS_MISMATCH`) dan `orders.address_gps_mismatch_confirmed`.
- Batas COD per tier: `cod_max_amount_new_buyer`, `cod_max_amount_regular` (`[DERIVED]` 500.000, FRD §4.0 tidak memuat REGULAR), `cod_max_amount_trusted`.
- Batas baris per order: `order_max_lines` (30, `[DERIVED]`).
- Hari untuk batas harian = hari WIB (Asia/Jakarta).

## Kode galat baru
`CART_STORE_MISMATCH` (409), `ITEM_UNAVAILABLE` (409), `ADDRESS_CONFIRMATION_REQUIRED` (422). Pesan `COD_BLOCKED`, `QUOTE_EXPIRED`, `OUT_OF_RADIUS`, `BELOW_MIN_ORDER`, `COD_LIMIT_EXCEEDED`, `ORDER_LIMIT` disesuaikan dengan spesifikasi.
