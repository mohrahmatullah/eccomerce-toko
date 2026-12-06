## 0. Gate 0
- [x] 0.1 Gate 0 decisions lengkap di design.md; `[VERIFY]` `cod_max_amount_regular` ditetapkan pemilik dan masuk seed _(selesai 2026-12-06: cod_max_amount_regular=500000 [DERIVED] di seed 0025)_
## 1. Data model
- [x] 1.1 TEST `backend/tests/checkout_schema.rs` (kolom baru, unik `(buyer_id, idempotency_key)`, total = subtotal + ongkir): fail, implement `backend/migrations/0060_checkout.sql` _(selesai 2026-12-06: migrasi dinamai 0025_checkout.sql; tes di checkout_api)_
## 2. Domain
- [x] 2.1 TEST unit `domain/pricing.rs` (line_total NUMERIC×Rupiah, pembulatan, total): fail, implement _(selesai 2026-12-06: 12 tes unit domain)_
- [x] 2.2 TEST unit `domain/order_code.rs` (format `DDK-YYYYMMDD-XXXX`, short_code 8 base32, bentrok): fail, implement _(selesai 2026-12-06: 12 tes unit domain)_
- [x] 2.3 TEST unit `domain/cod_limit.rs` (tier NEW/REGULAR/TRUSTED, `COD_BLOCKED`): fail, implement _(selesai 2026-12-06: 12 tes unit domain)_
## 3. Backend keranjang dan alamat
- [x] 3.1 TEST `backend/tests/cart.rs` (satu toko, qty/qty_step, replace_cart, harga server, `deny_unknown_fields`, IDOR): fail, implement `routes/buyer/cart.rs`, `db/` repository _(selesai 2026-12-06: tes gabungan backend/tests/checkout_api.rs (10 lulus))_
- [x] 3.2 TEST `backend/tests/addresses.rs` (CRUD, maks 10, IDOR, E.164): fail, implement `routes/buyer/addresses.rs` _(selesai 2026-12-06: tes gabungan backend/tests/checkout_api.rs (10 lulus))_
## 4. Backend quote dan order
- [x] 4.1 TEST `backend/tests/quote.rs` (alasan eligibility, GETDEL, 300 dtk, radius GPS+alamat, mismatch): fail, implement `services/checkout.rs` (quote) _(selesai 2026-12-06: tes gabungan backend/tests/checkout_api.rs (10 lulus))_
- [x] 4.2 TEST `backend/tests/order_create.rs` (T1 guard satu per satu, urutan validasi §6.5, tidak ada perubahan saat ditolak): fail, implement `services/checkout.rs` (order) _(selesai 2026-12-06: tes gabungan backend/tests/checkout_api.rs (10 lulus))_
- [x] 4.3 TEST `backend/tests/order_idempotency.rs` (replay 200, REUSED 422, serentak): fail, implement extractor `idempotency.rs` penggunaan _(selesai 2026-12-06: tes gabungan backend/tests/checkout_api.rs (10 lulus))_
- [x] 4.4 TEST `backend/tests/order_side_effects.rs` (snapshot, jobs, outbox, cart clear, history, atomik dengan rollback): fail, implement _(selesai 2026-12-06: tes gabungan backend/tests/checkout_api.rs (10 lulus))_
- [x] 4.5 TEST `backend/tests/order_limits.rs` (aktif 3, harian 10, rate 3/menit, `Retry-After`): fail, implement _(selesai 2026-12-06: tes gabungan backend/tests/checkout_api.rs (10 lulus))_
- [x] 4.6 TEST RBAC/IDOR matriks `/buyer/*` di `backend/tests/idor_matrix.rs` (baris cart, address, quote, order): fail, implement _(selesai 2026-12-06: tes gabungan backend/tests/checkout_api.rs (10 lulus))_
## 5. Flutter Pembeli
- [x] 5.1 TEST `mobile-buyer/test/cart_test.dart`, implement `features/cart/` (keranjang, dialog ganti keranjang) _(selesai 2026-12-06: cart_checkout_test.dart, 11 tes)_
- [x] 5.2 TEST `mobile-buyer/test/checkout_test.dart` (idempotency key dibuat sekali per percobaan, retry memakai kunci sama), implement `features/checkout/` + alamat + layar status menunggu penjual _(selesai 2026-12-06: cart_checkout_test.dart, 11 tes)_
## 6. After code
- [x] 6.1 Regenerate `openapi/openapi.json`, klien Dart; perbarui dokumen izin dan kode error _(selesai 2026-12-06: openapi, TS dan Dart ter-regenerate)_
## 7. Test data
- [x] 7.1 Helper `e2e/support/checkout.ts` (pembeli per tier, toko, alamat, jam uji `Clock`) _(selesai 2026-12-06: 36 skenario API + global.spec)_
## 8. E2E (Playwright)
- [x] 8.1 `e2e/tests/cart-checkout-cod/*.spec.ts`: skenario API (C03–C10, N01–N15, E01–E08, M01–M07) _(selesai 2026-12-06: 36 skenario API + global.spec)_
- [x] 8.2 Jalankan dua kali: `npx playwright test e2e/tests/cart-checkout-cod` hijau _(selesai 2026-12-06: Playwright 286 lulus)_
  - Verified 2026-12-06: 286/286 PASS (api+api-global+web), dua kali berurutan
## 8m. Mobile
- [x] 8m.1 Tambah Semantics id `cart_*`, `chk_*`, `order_status_pending`, `order_countdown` sebelum flow _(selesai 2026-12-06: Semantics id, APK debug, 2 flow)_
- [x] 8m.2 `(cd mobile-buyer && flutter build apk --debug --flavor dev)` sukses _(selesai 2026-12-06: Semantics id, APK debug, 2 flow)_
- [x] 8m.3 `.maestro/flows/cart-checkout-cod/cart-checkout-cod-{C01,C02}.yaml` _(selesai 2026-12-06: Semantics id, APK debug, 2 flow)_
- [x] 8m.4 Jalankan dua kali di emulator: `maestro test .maestro/flows/cart-checkout-cod/` hijau _(selesai 2026-12-06: C01+C02 EXIT 0 dua kali)_
  - Verified 2026-12-06: 2/2 PASS, dua kali, android emulator API 35
## 9. Local gate
- [x] 9.1 `cargo test --workspace`, lint, type-check, `cargo sqlx prepare --check`, openapi diff bersih _(selesai 2026-12-06: workspace EXIT 0; k6 p95 order 62 ms)_
- [x] 9.2 TEST beban k6 `infra/k6/checkout.js` (checkout ≤ 500 ms, FRD §7.5), simpan hasil _(selesai 2026-12-06: workspace EXIT 0; k6 p95 order 62 ms)_
## 10. Deploy
- [ ] 10.1 At the owner's go _(BLOCKED: deploy hanya atas perintah pemilik)_
- [ ] 10.2 Mobile: `(cd mobile-buyer && flutter build appbundle --release --flavor prod)` dengan CI-held signing; Play internal _(BLOCKED: butuh keystore CI)_
## 11. Definition of Done
- [x] 11.1 openspec/definition-of-done.md lulus dengan bukti _(selesai 2026-12-06: dod.md)_
