# Fraud dan reputasi (fraud-reputation)

## Kode strike dan peminta
| Kode | Target | Diminta oleh |
|---|---|---|
| `BUYER_LATE_CANCEL` | pembeli | batal pembeli setelah jendela gratis (`order_flow`, T7) |
| `BUYER_NO_SHOW` | pembeli | `DELIVERY_FAILED` (T12) |
| `SELLER_TIMEOUT` | penjual | job `AUTO_CANCEL_SELLER_TIMEOUT` (T9) |
| `SELLER_CANCEL` | penjual | batal penjual (T8) kecuali `BUYER_UNREACHABLE`/`ADDRESS_INVALID` dengan bukti chat |
| `SELLER_REFUND_DEFAULT` | penjual | `mark-defaulted` refund tunai |
| `MOCK_GPS` | pembeli/penjual | 3 `MOCK_FLAG` dalam 24 jam (`gps-integrity`) |

Semua lewat `db::fraud::strike` pada transaksi pemanggil (rollback ikut membatalkan strike dan efeknya). Masa berlaku `strike_expiry_days` (90).

## Efek otomatis
- Pembeli (dalam `strike_window_days`=30): 3 → blokir COD 7 hari (`cod_blocked_until`, job `RELEASE_COD_BAN`); 5 → `SUSPENDED` 14 hari (`status_reason='STRIKES_THRESHOLD'`); 7 → `BLACKLISTED` + hash PHONE dan DEVICE di `blacklists`.
- Penjual: tepat 3 → peringatan WA+FCM (`peringatan_strike_penjual`); ≥5 → toko `SUSPENDED` + flag `SELLER_SUSPENDED`.
- Demosi toko (`stores.demoted`): rasio auto-cancel+tolak > 30% dengan ≥10 pesanan dalam 14 hari; urutan default discovery turun.
- Tier pembeli: NEW → REGULAR (5 selesai, tanpa strike aktif) → TRUSTED (20 selesai, tanpa strike, rating ≥ 4,5 bila ada). Strike aktif menurunkan tier.
- `STRIKE_DECAY` harian menghitung ulang tier dan demosi; baris strike tidak pernah dihapus.

## Blacklist dan pola
- Penegakan di register, login dan checkout (`403 ACCOUNT_BLACKLISTED`). Nilai disimpan sebagai HMAC (`blacklists.value_hash`). Cache perangkat `dev:blocked:{fp}` 5 menit, dihapus saat admin menambah/mencabut; Redis mati jatuh ke DB.
- IP dari `X-Forwarded-For` hanya bila `TRUST_PROXY`, memakai elemen TERAKHIR (ditambahkan proxy tepercaya).
- Pola (SEC-24) menulis `fraud_flags` (idempoten per jenis+subjek): `CANCEL_BURST_DEVICE`, `REPEAT_STORE_CANCEL` (tier turun), `MULTI_ACCOUNT_DEVICE`, `MOCK_GPS_REPEAT`, `SELLER_SUSPENDED`. Pola "jarak mencurigakan" belum dibuat (frd-review A56).

## Endpoint
- `GET /seller/strikes` (penjual; parameter pemilik diabaikan).
- `POST /admin/users/{id}/strikes/reset` (SUPER_ADMIN, alasan wajib, audit `STRIKES_RESET`).
- `POST /admin/users/{id}/blacklist` dan `/blacklist/revoke` (SUPER, OPS, DISPUTE; audit).
- `POST /me/appeals` (akun terkena sanksi dan masih punya sesi: blokir COD atau toko ditangguhkan).
- `GET /admin/fraud-flags`.

## Visibilitas alamat (SEC-27)
Penjual melihat area kasar sebelum `ACCEPTED`; alamat penuh setelahnya; setelah pesanan final + `seller_address_visible_days` (7) `address_text`, `landmark`, `delivery_point` tidak dikirim (`address_hidden=true`). Admin tetap penuh.
