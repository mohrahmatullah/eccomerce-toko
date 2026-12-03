## Gate 0 decisions
### Actors and role matrix
| Role | Action | Grant/Refuse |
|---|---|---|
| BUYER | keranjang, alamat, quote, buat order (milik sendiri) | Grant |
| SELLER | `/buyer/cart*`, `/buyer/addresses*`, `/buyer/checkout/*`, `POST /buyer/orders` | Refuse 403 `FORBIDDEN_ROLE` |
| ADMIN (semua sub-peran) | endpoint `/buyer/*` | Refuse 403 `FORBIDDEN_ROLE` |
| BUYER `SUSPENDED` | order | Refuse 403 `ACCOUNT_SUSPENDED` |
| BUYER `BLACKLISTED` | order | Refuse 403 `ACCOUNT_BLACKLISTED` |
| BUYER dengan `cod_blocked_until` > now | order | Refuse 403 `COD_BLOCKED` |
| BUYER objek milik orang lain (alamat, quote) | akses | Refuse 404 `NOT_FOUND` |

### Data model
Tabel FRD §5.2 tanpa perubahan skema: `carts`, `cart_items`, `buyer_addresses`, `orders`, `order_items`, `order_status_history`, `idempotency_keys`, `jobs`, `notification_outbox`. Penambahan [DERIVED] via migrasi `0060_checkout.sql`: kolom `orders.address_gps_mismatch_confirmed BOOLEAN NOT NULL DEFAULT false`, setting `seller_reminder_offsets_sec`=[180,420] (menit 3 dan 7, FRD §3.7). `order_code` = `DDK-` + tanggal UTC `YYYYMMDD` + `-` + 4 hex acak huruf besar, ulang bila bentrok; `short_code` = 8 karakter base32 acak unik [DERIVED]; sequence `order_code_seq` tidak dibuat (frd-review A13).
Setting dipakai: `cod_max_amount_new_buyer`=150000, `cod_max_amount_trusted`=1000000, `max_active_orders_per_buyer`=3, `max_orders_per_buyer_per_day`=10, `address_gps_mismatch_m`=500, `seller_response_timeout_sec`=600, `mock_gps_policy`, `radius_global_max_m`.
Redis: `quote:{id}` TTL 300 dtk (`GETDEL` saat dipakai), `idem:{user}:{endpoint}:{key}`, `rl:*`.
`[VERIFY]` Batas COD tier `REGULAR`: FRD §4.0 hanya memuat `NEW` dan `TRUSTED`, SEC-21 menyebut "naik bertahap". Sementara `REGULAR` memakai `cod_max_amount_new_buyer`; pemilik menetapkan `cod_max_amount_regular` sebelum apply.
Urutan validasi `POST /buyer/orders` (FRD §6.5): auth+audience → integrity → idempotency → akun/COD aktif → rate limit → quote valid → guard T1 → transaksi.

### API / contract table
| Route | Operation | Permission | Notes |
|---|---|---|---|
| GET /buyer/cart | lihat keranjang | AuthBuyer | harga hasil server |
| PUT /buyer/cart/items/{product_id} | `{qty, note?, replace_cart?}` | AuthBuyer | qty 0 = hapus |
| DELETE /buyer/cart | kosongkan | AuthBuyer | 204 |
| GET/POST /buyer/addresses, PUT/DELETE /buyer/addresses/{id} | CRUD maks 10 | AuthBuyer | soft delete |
| POST /buyer/checkout/quote | `{address_id \| address_input, gps, confirm_pin?}` | AuthBuyer | `Quote` |
| POST /buyer/orders | `{quote_id, buyer_note?, gps, confirm_pin?}` + `Idempotency-Key` + `X-Integrity-Token` | AuthBuyer | 201 / 200 replay |

### Errors
| Status | Code | Message | Rule |
|---|---|---|---|
| 400 | VALIDATION_ERROR | Jumlah tidak valid. | qty |
| 400 | VALIDATION_ERROR | Idempotency-Key wajib diisi. | header |
| 400 | VALIDATION_ERROR | Catatan maksimal 200 karakter. | note |
| 400 | VALIDATION_ERROR | Maksimal 30 jenis produk per pesanan. | item ≤ 30 |
| 400 | VALIDATION_ERROR | Field tidak dikenal. | harga/total dari klien |
| 403 | FORBIDDEN_ROLE | Anda tidak memiliki akses. | role |
| 403 | ACCOUNT_SUSPENDED / ACCOUNT_BLACKLISTED | Akun Anda ditangguhkan. / Akun Anda diblokir. | status akun |
| 403 | COD_BLOCKED | COD Anda diblokir sementara. | `cod_blocked_until` |
| 403 | MOCK_LOCATION_DETECTED | Matikan aplikasi lokasi palsu. | GPS |
| 403 | INTEGRITY_FAILED | Perangkat tidak lolos verifikasi keamanan. | Play Integrity |
| 404 | NOT_FOUND | Data tidak ditemukan. | IDOR |
| 409 | CART_STORE_MISMATCH | Keranjang berisi produk dari toko lain. | [DERIVED] |
| 409 | PRICE_CHANGED | Harga berubah. Periksa kembali pesanan Anda. | + quote baru |
| 409 | STORE_CLOSED | Toko sedang tutup. | |
| 409 | INSUFFICIENT_STOCK | Stok tidak mencukupi. | |
| 409 | ITEM_UNAVAILABLE | Ada produk yang tidak tersedia. | [DERIVED code] |
| 409 | ALREADY_EXISTS | Maksimal 10 alamat. | [DERIVED] |
| 410 | QUOTE_EXPIRED | Penawaran sudah kedaluwarsa. Hitung ulang. | 300 dtk / sekali pakai |
| 422 | OUT_OF_RADIUS | Alamat antar di luar jangkauan toko. | |
| 422 | BELOW_MIN_ORDER | Pesanan di bawah minimum order toko. | |
| 422 | COD_LIMIT_EXCEEDED | Total melebihi batas COD akun Anda (Rp 150.000). | angka dari setting tier |
| 422 | IDEMPOTENCY_KEY_REUSED | Kunci idempotensi sudah dipakai untuk permintaan lain. | |
| 422 | ADDRESS_CONFIRMATION_REQUIRED | Konfirmasi titik antar di peta. | [DERIVED] |
| 429 | ORDER_LIMIT | Batas pesanan aktif tercapai. / Batas pesanan harian tercapai. | `Retry-After` |
| 429 | RATE_LIMITED | Terlalu banyak permintaan. Coba lagi nanti. | 3/menit order |

### Events
T1: `order.created` internal → `notification_outbox` (`order_baru_penjual` WHATSAPP, FCM prioritas tinggi), `jobs`: `AUTO_CANCEL_SELLER_TIMEOUT`, `SELLER_REMINDER_1`, `SELLER_REMINDER_2` (`dedupe_key` per order). Pub/Sub `ch:orders:{store_id}` dan `ch:orders:admin` `{order_id,status,version}`.

### Test data per scenario step
- Pembeli unik per tes dengan tier diatur lewat fixture (`NEW`, `TRUSTED`), token per role; `cod_blocked_until` diset untuk N05.
- Toko ACTIVE buka dengan produk Tomat 18.000/kg (`qty_step=0.5`), ongkir FLAT 3.000, `min_order_amount` 15.000; toko kedua untuk ganti keranjang.
- Alamat uji dalam radius (dekat toko) dan di luar; GPS uji; selisih 600 m untuk E02; `mock_gps_policy=WARN`/`BLOCK` per tes.
- Waktu dimajukan dengan `Clock` uji untuk N06 (quote 300 dtk).
- 3 order aktif dibuat lewat fixture untuk N10; 10 order hari ini untuk E03.

### Design system
- Design reference (ui-ux-pro-max): (gaya bersih v3: Minimalism & Swiss + Soft UI Evolution, kartu berbayangan tanpa garis, satu aksi oranye per layar) `design-system/daridanke/MASTER.md` + `tokens.css` + mockup `design-system/daridanke/mockups.html`: APK Pembeli layar 3 (checkout COD). Implementasi harus sesuai; selisih dengan mockup adalah FAIL, bukan kosmetik. Token Tailwind/ThemeData diturunkan dari `tokens.css`.
- Styling approach: `ThemeData` (Flutter, APK Pembeli); tokens file: `mobile-buyer/lib/core/theme/`; shared widgets: CartItemTile, QuoteSummary, AddressPicker, CountdownBanner; reference: lihat Design reference di atas
### Pages (web)
Tidak ada halaman web (pembeli hanya APK). Endpoint diuji via Playwright `request`.
### Screens (mobile only)
| Platform | Role | Screen | Element ids | States | Hidden / refused | Permissions | Offline behaviour |
|---|---|---|---|---|---|---|---|
| android | BUYER | Keranjang | `cart_screen`, `cart_item_<id>`, `cart_qty_plus_<id>`, `cart_qty_minus_<id>`, `cart_subtotal`, `cart_checkout`, `cart_replace_dialog`, `cart_replace_confirm` | empty, loading, item tak tersedia ditandai | tombol checkout nonaktif bila ada item tak tersedia | - | cache + banner; mutasi butuh online |
| android | BUYER | Checkout | `chk_address_picker`, `chk_pin_map`, `chk_note`, `chk_total`, `chk_cod_hint`, `chk_eligibility_error`, `chk_place_order` | loading, error per alasan eligibility | `chk_place_order` nonaktif bila `eligible=false` | ACCESS_FINE_LOCATION | butuh online |
| android | BUYER | Status menunggu penjual | `order_status_pending`, `order_countdown`, `order_cancel_button` | menunggu, kedaluwarsa | - | POST_NOTIFICATIONS | polling saat online |
### Device journey (mobile only)
1. Pembeli membuka detail produk (android), tap `product_add_to_cart`, membuka `cart_screen`, harus melihat item dan subtotal.
2. Pembeli tap `cart_checkout`, memilih alamat, harus melihat total dan "Siapkan uang pas Rp 30.000".
3. Pembeli tap `chk_place_order`, harus melihat `order_status_pending` dengan `order_countdown`.
### Build & release (mobile only)
| Flavor / scheme | App id | Backend URL | Signing source | Artifact | Channel |
|---|---|---|---|---|---|
| dev | com.daridanke.buyer | `--dart-define=API_BASE_URL` (throwaway) | debug keystore | APK debug | emulator |
| prod | com.daridanke.buyer | prod | CI secret `buyer.jks` | AAB | Play internal (at owner's go) |
### Browser journey
Tidak berlaku (tanpa halaman web); acuan perjalanan perangkat di atas.
### E2E scenarios
| Id | Type | Platform | Role | Page / screen | Steps | Expected | API/DB state | Data |
|---|---|---|---|---|---|---|---|---|
| cart-checkout-cod-C01 | common | android | BUYER | Keranjang | tambah produk | item + subtotal | cart_items 1 baris | toko A |
| cart-checkout-cod-C02 | common | android | BUYER | Checkout | pesan | countdown, "Siapkan uang pas Rp 30.000" | order PENDING_SELLER | toko A, alamat |
| cart-checkout-cod-C03 | common | api | BUYER | API | quote | 27.000 + 3.000 = 30.000 eligible | quote di Redis | keranjang 1,5 kg |
| cart-checkout-cod-C04 | common | api | BUYER | API | POST order | 201, history awal | orders + order_items | quote valid |
| cart-checkout-cod-C05 | common | api | BUYER | API | kirim ulang kunci | 200 + Idempotent-Replay | 1 order | kunci tetap |
| cart-checkout-cod-C06 | common | api | BUYER | API | simpan alamat | tampil di daftar | buyer_addresses | alamat |
| cart-checkout-cod-C07 | common | api | BUYER | API | replace_cart | keranjang toko baru | cart.store_id baru | 2 toko |
| cart-checkout-cod-C08 | common | api | BUYER | API | 1,5 kg | line_total 27.000 | NUMERIC(8,3) | Tomat |
| cart-checkout-cod-C09 | common | api | BUYER | API | efek samping | job, 2 reminder, outbox, cart kosong | jobs, outbox | order baru |
| cart-checkout-cod-C10 | common | api | BUYER TRUSTED | API | total 500.000 | 201 | order dibuat | pembeli TRUSTED |
| cart-checkout-cod-N01 | negative | api | BUYER | API | subtotal < min | 422 BELOW_MIN_ORDER | tak ada order | min 15.000 |
| cart-checkout-cod-N02 | negative | api | BUYER | API | GPS di luar radius | 422 OUT_OF_RADIUS | tak ada order | GPS jauh |
| cart-checkout-cod-N03 | negative | api | BUYER | API | toko tutup | 409 STORE_CLOSED | tak ada order | toko ditutup |
| cart-checkout-cod-N04 | negative | api | BUYER NEW | API | total 200.000 | 422 COD_LIMIT_EXCEEDED | tak ada order | tier NEW |
| cart-checkout-cod-N05 | negative | api | BUYER | API | cod_blocked_until | 403 COD_BLOCKED | tak ada order | blokir |
| cart-checkout-cod-N06 | negative | api | BUYER | API | quote 301 dtk | 410 QUOTE_EXPIRED | tak ada order | Clock uji |
| cart-checkout-cod-N07 | negative | api | BUYER | API | harga berubah | 409 PRICE_CHANGED + quote baru | tak ada order | produk |
| cart-checkout-cod-N08 | negative | api | BUYER | API | qty > stok | 409 INSUFFICIENT_STOCK | tak ada order | stok 2 |
| cart-checkout-cod-N09 | negative | api | BUYER | API | item INACTIVE | 409 ITEM_UNAVAILABLE | tak ada order | produk nonaktif |
| cart-checkout-cod-N10 | negative | api | BUYER | API | order ke-4 aktif | 429 ORDER_LIMIT | tak ada order | 3 order aktif |
| cart-checkout-cod-N11 | negative | api | BUYER | API | kunci sama, quote beda | 422 IDEMPOTENCY_KEY_REUSED | 1 order | 2 quote |
| cart-checkout-cod-N12 | negative | api | BUYER | API | qty 100 / 0,3 | 400 Jumlah tidak valid. | cart tak berubah | produk |
| cart-checkout-cod-N13 | negative | api | BUYER | API | item toko lain tanpa flag | 409 CART_STORE_MISMATCH | cart tak berubah | 2 toko |
| cart-checkout-cod-N14 | negative | api | BUYER | API | tanpa Idempotency-Key | 400 | tak ada order | quote valid |
| cart-checkout-cod-N15 | negative | api | SELLER | API | POST order token seller | 403 FORBIDDEN_ROLE | tak ada order | token seller |
| cart-checkout-cod-E01 | edge | api | BUYER | API | 2 permintaan serentak | 1 order | UNIQUE key | kunci sama |
| cart-checkout-cod-E02 | edge | api | BUYER | API | selisih GPS-alamat 600 m | 422 ADDRESS_CONFIRMATION_REQUIRED lalu lolos dengan confirm_pin | gps_integrity_events | selisih 600 m |
| cart-checkout-cod-E03 | edge | api | BUYER | API | order ke-11 hari ini | 429 ORDER_LIMIT harian | tak ada order | 10 order |
| cart-checkout-cod-E04 | edge | api | BUYER | API | GPS dalam, alamat luar | 422 OUT_OF_RADIUS | tak ada order | alamat jauh |
| cart-checkout-cod-E05 | edge | api | BUYER | API | 31 baris | 400 | tak ada order | 31 produk |
| cart-checkout-cod-E06 | edge | api | BUYER | API | login perangkat lain | keranjang sama | cart server | 2 device id |
| cart-checkout-cod-E07 | edge | api | BUYER | API | catatan HTML / 201 char | 400 / disanitasi | buyer_note bersih | catatan |
| cart-checkout-cod-E08 | edge | api | BUYER | API | alamat ke-11 | 409 ALREADY_EXISTS | 10 alamat | 10 alamat |
| cart-checkout-cod-M01 | mischief | api | SELLER | API | GET /buyer/cart | 403 | - | token seller |
| cart-checkout-cod-M02 | mischief | api | BUYER | API | `unit_price` di item | 400 Field tidak dikenal. | cart tak berubah | produk |
| cart-checkout-cod-M03 | mischief | api | BUYER | API | `total_amount` di order | 400 | tak ada order | quote |
| cart-checkout-cod-M04 | mischief | api | BUYER | API | quote dipakai 2× | 410 | 1 order | quote |
| cart-checkout-cod-M05 | mischief | api | BUYER | API | akun BLACKLISTED | 403 ACCOUNT_BLACKLISTED | tak ada order | akun blacklist |
| cart-checkout-cod-M06 | mischief | api | BUYER | API | is_mock=true | 403 MOCK_LOCATION_DETECTED | event gps | policy BLOCK |
| cart-checkout-cod-M07 | mischief | api | BUYER | API | address_id orang lain | 404 | tak ada quote | 2 pembeli |
### Open questions
None. (`[VERIFY]` batas COD `REGULAR` ditutup sebelum apply, lihat Data model.)
