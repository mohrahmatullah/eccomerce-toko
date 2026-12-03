## Why
Checkout COD adalah titik paling rawan fraud: order fiktif, harga dimanipulasi klien, double-submit, dan pengiriman ke luar radius. Checkout harus dihitung ulang server, idempoten, dan menegakkan semua guard T1 sebelum penjual diberi tahu. Cakupan FRD: BUY-CART-01, BUY-CHK-01..03, T1 (§3.3), §3.6 (titik antar), G3, §6.5 (quote dan order), §6.10 (batas order).

## What Changes
- ADDED keranjang server-side satu toko per keranjang (`GET /buyer/cart`, `PUT /buyer/cart/items/{product_id}`, `DELETE /buyer/cart`).
- ADDED alamat antar tersimpan (maks 10) dan `POST /buyer/checkout/quote` (subtotal, ongkir, total, kelayakan dengan alasan, berlaku 5 menit lewat `quote:{id}` `GETDEL`).
- ADDED `POST /buyer/orders` dengan `Idempotency-Key` wajib: validasi ulang penuh T1, snapshot harga/alamat/ongkir, status `PENDING_SELLER`, job `AUTO_CANCEL_SELLER_TIMEOUT` dan pengingat, baris outbox WA+FCM, keranjang dikosongkan.
- ADDED batas COD per tier, batas order aktif/harian, deteksi selisih GPS dan alamat, layar APK Pembeli (keranjang, checkout, status menunggu penjual, rincian COD).

## Non-goals
- Mekanisme idempotensi (`idempotency_keys`, Redis `idem:*`): milik `platform-foundation`; di sini hanya perilaku checkout.
- Perhitungan `trust_tier` dan strike: milik `fraud-reputation`; di sini hanya membaca `buyer_profiles.trust` dan `cod_blocked_until`.
- Pengiriman WA/FCM dan eksekusi job auto-cancel: milik `notifications-worker`; di sini hanya membuat baris `notification_outbox` dan `jobs`.
- Transisi T2 dan seterusnya, pembatalan oleh pembeli (T4), layar pelacakan: milik `order-lifecycle-handover`.
- CRUD alamat di layar Profil: milik `buyer-profile-reviews-privacy` (layar); API alamat dimiliki di sini karena checkout memerlukannya.
- Pembayaran non-tunai (FRD §7.8).

## Impact
- Pages per role: BUYER: layar keranjang, checkout, status menunggu penjual (APK). Tidak ada halaman web.
- APIs / events / data: `/buyer/cart*`, `/buyer/addresses*`, `POST /buyer/checkout/quote`, `POST /buyer/orders` (FRD §6.5); tabel `carts`, `cart_items`, `buyer_addresses`, `orders`, `order_items`, `order_status_history`, `idempotency_keys`, `jobs`, `notification_outbox`; cache `quote:{id}`, `idem:*`; jobs `AUTO_CANCEL_SELLER_TIMEOUT`, `SELLER_REMINDER_1`, `SELLER_REMINDER_2`.
- Modules called, events published or consumed: discovery (`eligible`, `compute_delivery_fee`), `gps-integrity` (Play Integrity, GPS), settings, `notifications-worker` (konsumsi outbox/jobs); event: order dibuat → outbox `order_baru_penjual` (WA) dan FCM.
- Builds on (accepted specs, active changes): `platform-foundation`, `auth-rbac-isolation`, `gps-integrity`, `catalog-products`, `discovery-radius`.
- Platforms: android (APK Pembeli) dan api; screens per role: BUYER: Keranjang, Checkout, Status menunggu penjual.
- E2E scenarios: 10 C, 15 N, 8 E, 7 M (Playwright api; Maestro android: C01, C02)

## Risks
- Double order: `Idempotency-Key` + `UNIQUE(buyer_id, idempotency_key)` + tes konkurensi.
- Harga/stok berubah antara quote dan order: `PRICE_CHANGED` dengan quote baru, stok divalidasi (tidak dikunci) saat T1.
- Batas COD tier `REGULAR` tidak ada di FRD §4.0: ditandai `[VERIFY]` di design.md; sementara memakai batas tier `NEW`.
