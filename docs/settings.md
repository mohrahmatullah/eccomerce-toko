# Pengaturan global (`system_settings`)

Sumber kebenaran: tabel `system_settings` (PostgreSQL). Nilai dibaca lewat cache Redis `cfg:{key}` (TTL 60 dtk, ±10%); perubahan menghapus kunci cache dan memublikasikan `ch:settings`. Bila Redis mati, pembacaan jatuh ke database.

Setiap perubahan divalidasi terhadap skema di `backend/crates/domain/src/settings_schema.rs` (tipe dan rentang) dan menulis riwayat append-only di `system_settings_history` dalam transaksi yang sama. Key di luar daftar ini ditolak (`NOT_FOUND`).

Mengubah nilai (operator): `api settings:set --key <key> --value <json> --by <email-admin>` (butuh `DATABASE_URL`; `REDIS_URL` agar cache ikut dihapus). Nanti dilakukan lewat Admin Console.

Tanda **[DERIVED]**: angka/key tidak ada di FRD; ditambahkan saat Gate 0 dan perlu persetujuan pemilik (lihat `openspec/frd-traceability.md`).

| Key | Default | Aturan | Keterangan |
|---|---|---|---|
| `radius_global_min_m` | `500` | bilangan bulat 200–2000 | Radius minimum yang boleh diset penjual (m) |
| `radius_global_max_m` | `10000` | bilangan bulat 2000–25000 | Radius maksimum penjual dan filter pembeli (m) |
| `buyer_radius_options_m` | `[1000,3000,5000,10000]` | daftar bilangan bulat | Opsi filter radius pembeli (m) |
| `seller_response_timeout_sec` | `600` | bilangan bulat 120–1800 | Batas respons penjual sebelum PENDING_SELLER dibatalkan otomatis (detik) |
| `dispatch_deadline_min` | `90` | bilangan bulat 30–240 | Batas ACCEPTED sampai OUT_FOR_DELIVERY (menit) |
| `out_for_delivery_max_min` | `180` | bilangan bulat 60–360 | Masa berlaku PIN serah-terima (menit) |
| `buyer_free_cancel_window_sec` | `300` | bilangan bulat 0–900 | Jendela batal gratis pembeli setelah ACCEPTED (detik) |
| `complaint_window_hours` | `24` | bilangan bulat 6–72 | Jendela komplain setelah DELIVERED_PAID (jam) |
| `dispute_seller_response_hours` | `24` | bilangan bulat 6–72 | Batas respons penjual pada sengketa (jam) |
| `dispute_buyer_message_limit` | `10` | bilangan bulat 1–50 `[DERIVED]` | Batas pesan pembeli per sengketa (`422 DISPUTE_MESSAGE_LIMIT`) |
| `dispute_admin_sla_hours` | `72` | bilangan bulat 24–168 | SLA admin memutus sengketa (jam) |
| `refund_settlement_hours` | `48` | bilangan bulat 12–120 | Batas penyelesaian pengembalian tunai (jam) |
| `handover_max_distance_m` | `150` | bilangan bulat 50–500 | Jarak maksimum penjual ke titik antar saat verifikasi PIN (m) |
| `address_gps_mismatch_m` | `500` | bilangan bulat 100–2000 | Selisih alamat dan GPS yang memicu konfirmasi (m) |
| `cod_max_amount_new_buyer` | `150000` | bilangan bulat ≥ 0 | Batas COD pembeli tier NEW (Rupiah) |
| `cod_max_amount_trusted` | `1000000` | bilangan bulat ≥ 0 | Batas COD pembeli tier TRUSTED (Rupiah) |
| `max_active_orders_per_buyer` | `3` | bilangan bulat 1–10 | Maksimum pesanan aktif per pembeli |
| `max_orders_per_buyer_per_day` | `10` | bilangan bulat ≥ 1 | Maksimum pesanan per pembeli per hari |
| `strike_threshold_cod_ban` | `3` | bilangan bulat ≥ 1 | Jumlah strike 30 hari yang memblokir COD 7 hari |
| `strike_threshold_suspend` | `5` | bilangan bulat ≥ 1 | Jumlah strike yang menangguhkan akun |
| `otp_ttl_sec` | `300` | bilangan bulat ≥ 1 | Masa berlaku OTP (detik) |
| `otp_max_attempts` | `5` | bilangan bulat ≥ 1 | Maksimum percobaan verifikasi OTP |
| `otp_resend_cooldown_sec` | `60` | bilangan bulat ≥ 0 | Jeda kirim ulang OTP (detik) |
| `maintenance_mode` | `false` | true/false | Mode pemeliharaan (503 MAINTENANCE terkontrol) |
| `min_app_version.buyer` | `"1.0.0"` | semver `x.y.z` | Versi minimum APK Pembeli (force-update 426) |
| `min_app_version.seller` | `"1.0.0"` | semver `x.y.z` | Versi minimum APK Penjual (force-update 426) |
| `mock_gps_policy` | `"BLOCK"` | salah satu: BLOCK, WARN | Kebijakan lokasi palsu: BLOCK atau WARN |
| `platform_fee_percent` | `0` | bilangan bulat 0–30 | Biaya platform dalam persen (v1 = 0, hook monetisasi) |
| `integrity_mode` | `"REAL"` | salah satu: STUB, REAL | [DERIVED] Mode Play Integrity: STUB atau REAL |
| `delivery_failed_contest_hours` | `24` | bilangan bulat 1–72 | [DERIVED] Jendela sanggah pembeli setelah DELIVERY_FAILED (jam, T21) |
| `cancel_during_delivery_min_seller_distance_m` | `300` | bilangan bulat 100–1000 | [DERIVED] Jarak minimum penjual dari titik antar agar pembeli boleh batal saat OUT_FOR_DELIVERY (m, T13) |
| `seller_address_visible_days` | `7` | bilangan bulat 1–30 | [DERIVED] Lama alamat pembeli terlihat penjual setelah selesai (hari) |
| `seller_offline_after_min` | `120` | bilangan bulat 30–1440 | [DERIVED] Penjual dianggap offline setelah tidak terlihat (menit) [VERIFY] |
| `auto_close_after_missed_orders` | `2` | bilangan bulat 1–10 | [DERIVED] Toko ditutup otomatis setelah pesanan terlewat berturut-turut |
| `delivery_failed_min_wait_min` | `15` | bilangan bulat 5–60 | [DERIVED] Waktu tunggu minimum sebelum menandai gagal antar (menit, T12) |
| `prohibited_keywords` | `[]` | daftar teks | Kata terlarang pada nama/deskripsi produk (case-insensitive); produk cocok ditandai moderasi (catalog-products, frd-review A6) |
| `allow_non_id` | `false` | boolean | Izinkan koordinat di luar bounding box Indonesia pada discovery (hanya uji/pengembangan, SYS-03) |
| `cod_max_amount_regular` | `500000` | integer (Rp) | Batas COD tier REGULAR [DERIVED: FRD §4.0 hanya memuat NEW dan TRUSTED] |
| `dispatch_radius_tolerance_m` | `100` | integer 0–1000 (m) | Toleransi GPS penjual di luar radius toko saat Mulai antar (T10) [DERIVED][VERIFY: ditetapkan 100 m] |
| `require_handover_photo` | `false` | boolean | Foto bukti serah-terima wajib; selalu wajib bila memakai override jarak (T11) [DERIVED] |
| `mask_phone` | `true` | boolean | Samarkan nomor pembeli sebelum ACCEPTED [DERIVED] |
| `strike_expiry_days` | `90` | integer 1–365 (hari) | Masa berlaku strike yang diminta transisi order (`strike_decay` FRD §6.10) [DERIVED] |
| `order_max_lines` | `30` | integer 1–100 | Maksimum jenis produk per pesanan [DERIVED] |
| `strike_threshold_blacklist` | `7` | bilangan bulat ≥ 1 `[DERIVED]` | Strike aktif yang memblacklist pembeli (PHONE + DEVICE) |
| `cod_ban_days` | `7` | bilangan bulat ≥ 1 `[DERIVED]` | Lama blokir COD (hari) |
| `strike_window_days` | `30` | bilangan bulat ≥ 1 `[DERIVED]` | Jendela hitung ambang strike (hari) |
| `buyer_suspend_days` | `14` | bilangan bulat ≥ 1 `[DERIVED]` | Lama suspend pembeli karena strike (hari) |
| `seller_demote_ratio_pct` | `30` | bilangan bulat 1–100 `[DERIVED]` | Rasio auto-cancel+tolak (%) yang menurunkan peringkat toko (strictly greater) |
| `seller_demote_min_orders` | `10` | bilangan bulat ≥ 1 `[DERIVED]` | Minimal pesanan dalam jendela demosi |
| `seller_demote_window_days` | `14` | bilangan bulat ≥ 1 `[DERIVED]` | Jendela demosi (hari) |
| `seller_strike_warn_threshold` | `3` | bilangan bulat ≥ 1 `[DERIVED]` | Strike penjual yang memicu peringatan (tepat sama) |
| `seller_strike_suspend_threshold` | `5` | bilangan bulat ≥ 1 `[DERIVED]` | Strike penjual yang menangguhkan toko |
| `regular_min_orders` | `5` | bilangan bulat ≥ 1 `[DERIVED]` | Pesanan selesai untuk tier REGULAR |
| `trusted_min_orders` | `20` | bilangan bulat ≥ 1 `[DERIVED]` | Pesanan selesai untuk tier TRUSTED |
| `trusted_min_avg_rating_x10` | `45` | bilangan bulat 10–50 `[VERIFY]` | Rating minimum TRUSTED (x10); rating kosong tidak menghalangi |
| `pattern_cancel_per_device_24h` | `5` | bilangan bulat ≥ 1 `[VERIFY]` | Pembatalan per perangkat 24 jam yang membuat flag |
| `pattern_accounts_per_device` | `3` | bilangan bulat ≥ 1 `[VERIFY]` | Akun pembeli per perangkat yang membuat flag |
| `pattern_repeat_store_cancel` | `3` | bilangan bulat ≥ 1 `[VERIFY]` | Pembatalan ke toko sama (7 hari) yang membuat flag |
| `mock_gps_strike_incidents` | `3` | bilangan bulat ≥ 1 `[DERIVED]` | Insiden MOCK_FLAG 24 jam yang membuat strike MOCK_GPS |

## Catatan

- `buyer_radius_options_m`: opsi di atas `radius_global_max_m` disaring saat dibaca (`/public/config`), bukan ditolak saat ditulis.
- Limit rate limit (FRD §6.10) berada di katalog kode `cache::rate_limit::policies`, bukan di tabel ini; hanya yang punya padanan setting (OTP, pesanan per hari) dipasang dari sini.
- Key `[DERIVED]` lain (strike, GPS risk, retensi, `prohibited_keywords`, `auth_min_iat`, dst.) disemai oleh migrasi change pemiliknya.
