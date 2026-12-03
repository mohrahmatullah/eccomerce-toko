## 0. Gate 0
- [ ] 0.1 Gate 0 decisions lengkap di design.md; `[VERIFY]` `cod_max_amount_regular` ditetapkan pemilik dan masuk seed
## 1. Data model
- [ ] 1.1 TEST `backend/tests/checkout_schema.rs` (kolom baru, unik `(buyer_id, idempotency_key)`, total = subtotal + ongkir): fail, implement `backend/migrations/0060_checkout.sql`
## 2. Domain
- [ ] 2.1 TEST unit `domain/pricing.rs` (line_total NUMERIC×Rupiah, pembulatan, total): fail, implement
- [ ] 2.2 TEST unit `domain/order_code.rs` (format `DDK-YYYYMMDD-XXXX`, short_code 8 base32, bentrok): fail, implement
- [ ] 2.3 TEST unit `domain/cod_limit.rs` (tier NEW/REGULAR/TRUSTED, `COD_BLOCKED`): fail, implement
## 3. Backend keranjang dan alamat
- [ ] 3.1 TEST `backend/tests/cart.rs` (satu toko, qty/qty_step, replace_cart, harga server, `deny_unknown_fields`, IDOR): fail, implement `routes/buyer/cart.rs`, `db/` repository
- [ ] 3.2 TEST `backend/tests/addresses.rs` (CRUD, maks 10, IDOR, E.164): fail, implement `routes/buyer/addresses.rs`
## 4. Backend quote dan order
- [ ] 4.1 TEST `backend/tests/quote.rs` (alasan eligibility, GETDEL, 300 dtk, radius GPS+alamat, mismatch): fail, implement `services/checkout.rs` (quote)
- [ ] 4.2 TEST `backend/tests/order_create.rs` (T1 guard satu per satu, urutan validasi §6.5, tidak ada perubahan saat ditolak): fail, implement `services/checkout.rs` (order)
- [ ] 4.3 TEST `backend/tests/order_idempotency.rs` (replay 200, REUSED 422, serentak): fail, implement extractor `idempotency.rs` penggunaan
- [ ] 4.4 TEST `backend/tests/order_side_effects.rs` (snapshot, jobs, outbox, cart clear, history, atomik dengan rollback): fail, implement
- [ ] 4.5 TEST `backend/tests/order_limits.rs` (aktif 3, harian 10, rate 3/menit, `Retry-After`): fail, implement
- [ ] 4.6 TEST RBAC/IDOR matriks `/buyer/*` di `backend/tests/idor_matrix.rs` (baris cart, address, quote, order): fail, implement
## 5. Flutter Pembeli
- [ ] 5.1 TEST `mobile-buyer/test/cart_test.dart`, implement `features/cart/` (keranjang, dialog ganti keranjang)
- [ ] 5.2 TEST `mobile-buyer/test/checkout_test.dart` (idempotency key dibuat sekali per percobaan, retry memakai kunci sama), implement `features/checkout/` + alamat + layar status menunggu penjual
## 6. After code
- [ ] 6.1 Regenerate `openapi/openapi.json`, klien Dart; perbarui dokumen izin dan kode error
## 7. Test data
- [ ] 7.1 Helper `e2e/support/checkout.ts` (pembeli per tier, toko, alamat, jam uji `Clock`)
## 8. E2E (Playwright)
- [ ] 8.1 `e2e/tests/cart-checkout-cod/*.spec.ts`: skenario API (C03–C10, N01–N15, E01–E08, M01–M07)
- [ ] 8.2 Jalankan dua kali: `npx playwright test e2e/tests/cart-checkout-cod` hijau
  - Verified (isi saat tick: tanggal, commit, hasil): n/n PASS, twice
## 8m. Mobile
- [ ] 8m.1 Tambah Semantics id `cart_*`, `chk_*`, `order_status_pending`, `order_countdown` sebelum flow
- [ ] 8m.2 `(cd mobile-buyer && flutter build apk --debug --flavor dev)` sukses
- [ ] 8m.3 `.maestro/flows/cart-checkout-cod/cart-checkout-cod-{C01,C02}.yaml`
- [ ] 8m.4 Jalankan dua kali di emulator: `maestro test .maestro/flows/cart-checkout-cod/` hijau
  - Verified (isi saat tick: tanggal, commit, hasil): 2/2 PASS, twice, android
## 9. Local gate
- [ ] 9.1 `cargo test --workspace`, lint, type-check, `cargo sqlx prepare --check`, openapi diff bersih
- [ ] 9.2 TEST beban k6 `infra/k6/checkout.js` (checkout ≤ 500 ms, FRD §7.5), simpan hasil
## 10. Deploy
- [ ] 10.1 At the owner's go
- [ ] 10.2 Mobile: `(cd mobile-buyer && flutter build appbundle --release --flavor prod)` dengan CI-held signing; Play internal
## 11. Definition of Done
- [ ] 11.1 openspec/definition-of-done.md lulus dengan bukti
