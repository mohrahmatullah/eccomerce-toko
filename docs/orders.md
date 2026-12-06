# Siklus pesanan dan serah-terima (order-lifecycle-handover)

Sumber: `FRD.md` §3.5, §4.0, §6.1; spec `openspec/changes/order-lifecycle-handover`.

## Mesin status
`domain::order_state` memuat 22 tepi (T2..T21) beserta aktor yang berhak. Status hanya berubah lewat `db::order_flow::change`
(satu transaksi: `SELECT ... FOR UPDATE`, cek `version`, `UPDATE`, baris `order_status_history`) dan trigger DB `enforce_order_transition`.
Pasangan tak valid = `409 INVALID_STATE_TRANSITION`; versi basi = `409 VERSION_CONFLICT`.

## Endpoint
| Peran | Endpoint |
|---|---|
| Pembeli | `GET /buyer/orders`, `GET /buyer/orders/{id}`, `POST .../cancel`, `GET .../handover`, `POST .../confirm-received`, `GET/POST .../messages` |
| Penjual | `GET /seller/orders` (+`summary`, `export.csv`, `stream`), `GET /seller/orders/{id}`, `POST .../{accept,reject,preparing,dispatch,location,deliver,delivery-failed,cancel}`, `POST .../handover/reissue`, `GET/POST .../messages` |
| Admin | `GET /admin/orders` (+`stream`), `GET /admin/orders/{id}`, `POST .../force-cancel` (izin `ForceCancelOrder`) |

## PIN serah-terima
PIN 6 digit (CSPRNG) diterbitkan saat `dispatch`; disimpan sebagai hash argon2id (pepper dari konfigurasi) dan AES-GCM (AAD per pesanan) agar pembeli bisa melihatnya lagi.
PIN tidak pernah dikirim ke penjual, WhatsApp, atau log. Penjual hanya memanggil `deliver` dengan `pin` atau `qr_payload` (`ddk-pin:v1:{order_id}:{pin}`).
Urutan cek `deliver`: format PIN, jarak (`OUT_OF_RANGE`), kunci, kedaluwarsa, PIN. Lima salah = `423 PIN_LOCKED` selama 30 menit (flag admin tercatat).

## Pengaturan
`dispatch_radius_tolerance_m`, `require_handover_photo`, `mask_phone`, `strike_expiry_days` (lihat `docs/settings.md`); angka lain memakai setting yang sudah ada
(`buyer_free_cancel_window_sec`, `dispatch_deadline_min`, `out_for_delivery_max_min`, `delivery_failed_min_wait_min`, `handover_max_distance_m`, ...).

## Real-time
Redis pub/sub `ch:orders:{store}` dan `ch:orders:admin` dipublikasikan setelah commit. SSE butuh Redis (503 bila mati); klien jatuh ke polling `updated_since`.
