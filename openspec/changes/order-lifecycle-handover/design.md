## Gate 0 decisions

### Actors and role matrix
| Role | Action | Grant/Refuse |
|---|---|---|
| BUYER | Lihat/batalkan/konfirmasi pesanan sendiri, ambil PIN, chat | Grant (◐ milik sendiri) |
| BUYER | Accept/reject/preparing/dispatch/deliver/delivery-failed | Refuse `403 FORBIDDEN_ROLE` |
| SELLER | Accept, reject, preparing, dispatch, deliver, delivery-failed, cancel, reissue PIN, chat | Grant (◐ toko sendiri) |
| SELLER | Baca PIN (`/buyer/.../handover`), batalkan lewat T7/T13 | Refuse `403 FORBIDDEN_ROLE` |
| SUPPORT_VIEWER | Baca pesanan | Grant; force-cancel Refuse `403` |
| OPS_ADMIN, DISPUTE_MEDIATOR, SUPER_ADMIN | Baca + force-cancel (alasan wajib) | Grant |
| SYSTEM | T5, T9, T15 lewat worker | Grant |
| Pihak lain (bukan pemilik) | Objek pesanan | Refuse `404 NOT_FOUND` |

Keputusan pemisahan: `OrderStateMachine::apply(order, event, actor)` dimiliki change ini (T2–T13, T15 + tepi T21 dalam trigger); `notifications-worker` hanya menjalankan job dan memanggil fungsi ini untuk T5/T9/T15.

### Data model
Tabel dari FRD §5.2: `orders` (status, `version`, `expires_at`, `dispatch_deadline_at`, `complaint_deadline_at`, `seller_phone_revealed`, `cancelled_by`), `order_items` (`stock_deducted`), `order_status_history` (append-only), `order_handovers` (`pin_hash`, `pin_encrypted`, `attempts`, `locked_until`, `reissue_count`, `override_reason`), `order_delivery_failures`, `order_messages`. Trigger `enforce_order_transition` memuat 22 pasangan termasuk `('DELIVERY_FAILED','DISPUTED')` (T21).
Migrasi baru `[DERIVED]`: kolom `order_handovers.view_count INT NOT NULL DEFAULT 0` (pembukaan PIN tercatat, BUY-ORD-03); kolom `orders.seller_last_gps GEOGRAPHY(Point,4326)` untuk T13; `order_delivery_failures.failed_at`. Penambahan pengaturan: `delivery_failed_min_wait_min`=15, `cancel_during_delivery_min_seller_distance_m`=300, `delivery_failed_contest_hours`=24, `dispatch_radius_tolerance_m` [VERIFY nilai awal diusulkan 100 m, ditetapkan owner sebelum apply], `require_handover_photo`=false, `mask_phone`=true.

### API / contract table
| Route | Operation | Permission | Notes |
|---|---|---|---|
| GET `/buyer/orders`, `/buyer/orders/{id}` | daftar/detail, `updated_since` | AuthBuyer ◐ | `is_final` `[DERIVED]` |
| POST `/buyer/orders/{id}/cancel` | T4/T7/T13 | AuthBuyer ◐ | `{reason_code, reason_text?}` |
| GET `/buyer/orders/{id}/handover` | PIN + QR | AuthBuyer ◐ | hanya `OUT_FOR_DELIVERY`; `view_count`++ |
| POST `/buyer/orders/{id}/confirm-received` | T15 | AuthBuyer ◐ | |
| GET/POST `/buyer/orders/{id}/messages` | chat | AuthBuyer ◐ | 1–300 karakter |
| GET `/seller/orders`, `/seller/orders/{id}` | daftar/detail | AuthSeller ◐ | nomor hanya bila `seller_phone_revealed` |
| POST `/seller/orders/{id}/accept` `{version}` | T2 | AuthSeller ◐ | |
| POST `…/reject` `{reason_code, reason_text?}` | T3 | AuthSeller ◐ | |
| POST `…/preparing` | T6 | AuthSeller ◐ | |
| POST `…/dispatch` `{gps}` + `X-Integrity-Token` | T10 | AuthSeller ◐ | |
| POST `…/deliver` `{pin, gps, photo_media_id?, override_reason?}` + integrity | T11 | AuthSeller ◐ | |
| POST `…/delivery-failed` `{gps, note, photo_media_id, contact_attempts}` | T12 | AuthSeller ◐ | |
| POST `…/cancel` `{reason_code, reason_text}` | T8 | AuthSeller ◐ | |
| POST `…/handover/reissue` `{reason}` | PIN baru | AuthSeller ◐ | 204 |
| GET `/seller/orders/export.csv` `[DERIVED]` | SEL-ORD-07 | AuthSeller ◐ | |
| GET `/admin/orders`, `/admin/orders/{id}`, `/admin/orders/stream` (SSE) | monitoring | semua admin baca | |
| POST `/admin/orders/{id}/force-cancel` `{reason}` | batal paksa | OPS+, MEDIATOR, SUPER | audit |
| (test only) POST `/__test__/clock/advance` `{seconds}` | majukan Clock | aktif hanya `E2E_TEST_HOOKS=1` | `[DERIVED]` |

### Errors
| Status | Code | Message | Rule |
|---|---|---|---|
| 400 | `VALIDATION_ERROR` | Input tidak valid. | field tak dikenal, alasan kosong, PIN bukan 6 digit, chat >300 |
| 403 | `FORBIDDEN_ROLE` | Anda tidak berhak mengakses ini. | peran salah |
| 403 | `MOCK_LOCATION_DETECTED` / `INTEGRITY_FAILED` | Matikan aplikasi lokasi palsu. / Perangkat tidak lolos verifikasi. | dispatch/deliver/delivery-failed |
| 404 | `NOT_FOUND` | Data tidak ditemukan. | bukan pemilik |
| 409 | `INVALID_STATE_TRANSITION` | Perubahan status tidak diizinkan. | pasangan di luar tabel; terima lewat `expires_at` |
| 409 | `INSUFFICIENT_STOCK` | Stok tidak mencukupi. | T2 |
| 409 | `VERSION_CONFLICT` | Pesanan sudah berubah, muat ulang. | `version` basi |
| 410 | `PIN_EXPIRED` | PIN sudah kedaluwarsa. | |
| 422 | `PIN_INVALID` | PIN salah. Sisa percobaan: N | |
| 422 | `OUT_OF_RANGE` | Anda terlalu jauh dari titik antar (N m). | T11, T12 |
| 422 | `DELIVERY_FAILED_TOO_EARLY` | Tunggu minimal 15 menit sebelum menandai gagal. | `[DERIVED]` |
| 423 | `PIN_LOCKED` | Terlalu banyak percobaan. Coba lagi 30 menit. | |

### Events
`order.status_changed {order_id,status,version}` → baris `notification_outbox` (WA/FCM, template di `notifications-worker`) + Redis `ch:orders:{store_id}`, `ch:orders:admin`. Job: `AUTO_CANCEL_SELLER_TIMEOUT`, `AUTO_CANCEL_NOT_DISPATCHED`, `OUT_FOR_DELIVERY_OVERDUE`, `COMPLETE_ORDER` (handler dipanggil runner). Permintaan strike ke `fraud-reputation`: `BUYER_LATE_CANCEL`, `BUYER_NO_SHOW`, `SELLER_CANCEL`, `SELLER_AUTO_CANCEL`.

### Test data per scenario step
| Fixture | Isi |
|---|---|
| `seller-A` + `store-A` (ACTIVE, radius 3000 m, titik T) | produk `P-tomat` stok 10 (`track_stock=true`), `P-nasi` `track_stock=false` |
| `seller-B` + `store-B` | untuk IDOR |
| `buyer-A`, `buyer-B` | tier NEW, COD limit 150000 |
| `order-pending`, `order-accepted`, `order-preparing`, `order-out`, `order-delivered` | dibuat lewat helper API tiap skenario dengan kode unik `DDK-<ts>-<rand>` |
| `admin-ops`, `admin-viewer` | `OPS_ADMIN`, `SUPPORT_VIEWER` dengan storageState (TOTP dummy dev) |
Tiap skenario membuat baris bernama unik; stok produk dibuat per skenario agar paralel aman. GPS dev: `integrity_mode=STUB`, `mock_gps_policy=WARN` hanya di lingkungan test (frd-review A2).

### Design system
- Design reference (ui-ux-pro-max): (gaya bersih v3: Minimalism & Swiss + Soft UI Evolution, kartu berbayangan tanpa garis, satu aksi oranye per layar) `design-system/daridanke/MASTER.md` + `tokens.css` + mockup `design-system/daridanke/mockups.html`: APK Pembeli layar 4 (PIN), APK Penjual layar 2 (pesanan masuk) dan 5 (input PIN). Implementasi harus sesuai; selisih dengan mockup adalah FAIL, bukan kosmetik. Token Tailwind/ThemeData diturunkan dari `tokens.css`. ADM-ORD-01 memakai tabel Web Admin 1 (pesanan berjalan, kolom sisa waktu, baris macet bergaris merah). Sidebar admin hijau tua (`--sidebar-*` di tokens.css), top bar dengan breadcrumb dan avatar.
- Styling approach: Tailwind CSS (web), `ThemeData` (Flutter); tokens file: `web/tailwind.config.ts` (PROPOSED), `lib/core/theme/` di kedua app; shared components: `OrderCard`, `Timeline`, `PinInput` (web), `OrderTimeline`, `PinDisplay` (Flutter); reference: lihat Design reference di atas (tidak ada mock di FRD)

### Pages (web)
| Role | Menu path | Route | Controls seen | Hidden | Refusal on direct URL | Tokens / components used | Breakpoints checked |
|---|---|---|---|---|---|---|---|
| SELLER | Pesanan | `/seller/orders` | filter status/tanggal, kartu pesanan, Terima/Tolak, Ekspor CSV | tombol admin | role lain → halaman "Anda tidak berhak mengakses halaman ini." | `OrderCard`, `Badge`, `Table`; token warna status | 360, 768 |
| SELLER | Pesanan › detail | `/seller/orders/[id]` | linimasa, Siapkan, Mulai antar, input PIN, Gagal, Batal, chat | nomor pembeli sebelum ACCEPTED, PIN | pesanan toko lain → "Pesanan tidak ditemukan." | `Timeline`, `PinInput`, `Modal` | 360, 768 |
| ADMIN | Pesanan | `/admin/orders` | tabel real-time, filter, indikator macet | Batalkan paksa untuk SUPPORT_VIEWER | seller → "Anda tidak berhak mengakses halaman ini." | `Table`, `Badge` | 768, 1280 |
| ADMIN | Pesanan › detail | `/admin/orders/[id]` | linimasa, log PIN/GPS, Batalkan paksa | tombol paksa untuk SUPPORT_VIEWER | idem | `Timeline`, `Modal` | 768, 1280 |

### Screens (mobile only)
| Platform | Role | Screen | Element ids (testID / accessibilityId) | States (empty/loading/error) | Hidden / refused | Permissions | Offline behaviour |
|---|---|---|---|---|---|---|---|
| android | BUYER | Daftar pesanan | `orders_tab_active`, `orders_tab_history`, `order_card_{code}` | kosong, memuat, error | — | notifikasi | cache + banner `offline_banner` |
| android | BUYER | Detail pesanan | `order_timeline`, `order_cancel_btn`, `order_whatsapp_btn`, `order_confirm_received_btn` | memuat, error | `order_whatsapp_btn` hidden sebelum ACCEPTED | — | aksi nonaktif |
| android | BUYER | Dialog batal | `cancel_reason_{code}`, `cancel_impact_text`, `cancel_confirm_btn` | tanpa alasan = disabled | — | — | — |
| android | BUYER | PIN serah-terima | `handover_pin_text`, `handover_qr`, `handover_countdown`, `handover_warning` | kedaluwarsa `handover_expired_text` | `FLAG_SECURE` aktif | — | ambil ulang saat online |
| android | SELLER | Pesanan baru | `new_order_countdown`, `new_order_accept_btn`, `new_order_reject_btn`, `reject_reason_{code}` | stok kurang `stock_conflict_dialog` | nomor pembeli masked | notifikasi prioritas tinggi, suara | — |
| android | SELLER | Detail pesanan | `seller_preparing_btn`, `seller_dispatch_btn`, `seller_cancel_btn`, `seller_failed_btn` | `seller_failed_btn` disabled+alasan | — | lokasi presisi | — |
| android | SELLER | Serah-terima | `deliver_pin_input`, `deliver_scan_qr_btn`, `deliver_submit_btn`, `deliver_lockout_text`, `deliver_cash_text` | lockout | — | kamera, lokasi | — |

### Device journey (mobile only)
1. BUYER (android) membuka detail pesanan `PREPARING`, harus melihat linimasa 3 tahap dan tombol WhatsApp.
2. BUYER membuka dialog batal 400 detik setelah ACCEPTED, harus melihat teks dampak strike dan tombol konfirmasi nonaktif sampai alasan dipilih.
3. SELLER (android) menerima push pesanan baru, harus melihat layar hitung mundur dan alarm; menekan Terima.
4. SELLER menekan Mulai antar; BUYER membuka layar PIN dan melihat PIN, QR dan hitung mundur; menutup dan membuka ulang app, PIN sama tampil.
5. SELLER memasukkan PIN benar; BUYER melihat "Pesanan Diterima Baik" dan menekannya, ulasan terbuka.

### Build & release (mobile only)
| Flavor / scheme | App id | Backend URL | Signing source | Artifact (APK/AAB) | Channel |
|---|---|---|---|---|---|
| dev | `com.daridanke.buyer` | `--dart-define=API_BASE_URL` (backend uji sekali pakai) | debug keystore | `build/app/outputs/flutter-apk/app-dev-debug.apk` `TODO(verify)` | lokal/emulator |
| dev | `com.daridanke.seller` | idem | debug keystore | idem | lokal/emulator |
| prod | kedua app id | prod | CI secret `buyer.jks` / `seller.jks` | AAB | Play internal track (aksi owner) |

### Browser journey
1. SELLER membuka `/seller/orders`, menekan Terima pada pesanan baru, harus melihat status "Diterima" dan stok berkurang di daftar produk.
2. SELLER membuka `/seller/orders/[id]`, menekan Siapkan lalu Mulai antar, harus melihat "PIN dikirim ke pembeli" tanpa PIN.
3. SELLER memasukkan PIN salah 5 kali, harus melihat "Terlalu banyak percobaan. Coba lagi 30 menit." dan input nonaktif.
4. OPS_ADMIN membuka `/admin/orders`, melihat indikator macet, membatalkan paksa dengan alasan, harus melihat status berubah dan entri audit.
5. SELLER membuka `/admin/orders` langsung, harus melihat penolakan.

### E2E scenarios
| Id | Type | Platform (web/android/ios) | Role | Page / screen | Steps | Expected (what the user sees) | API/DB state | Data |
|---|---|---|---|---|---|---|---|---|
| order-lifecycle-handover-C01 | common | api (+web) | BUYER, SELLER | `/seller/orders/[id]` | accept → preparing → dispatch → deliver PIN; chat | status tiap langkah, "Terima tunai Rp …" | `DELIVERED_PAID`, stok turun, riwayat lengkap | order-pending |
| order-lifecycle-handover-C02 | common | android | BUYER | detail, dialog batal, PIN, konfirmasi | lihat linimasa, buka PIN, ulang buka, konfirmasi diterima | PIN sama tampil, ulasan terbuka | `COMPLETED`, `view_count`≥2 | order-out |
| order-lifecycle-handover-C03 | common | android | SELLER | pesanan baru, serah-terima | terima, antar, scan QR | alarm, "PIN dikirim ke pembeli" | `DELIVERED_PAID` | order-pending |
| order-lifecycle-handover-C04 | common | web | SELLER | `/seller/orders` | tolak, batal dengan alasan, ekspor CSV | status + CSV | `REJECTED_BY_SELLER`, `CANCELLED_BY_SELLER` | 2 order |
| order-lifecycle-handover-C05 | common | web | OPS_ADMIN | `/admin/orders` | batalkan paksa | status + audit | `admin_audit_logs`+1 | order-preparing |
| order-lifecycle-handover-N01 | negative | api | semua | — | tiap pasangan tak valid | `409 INVALID_STATE_TRANSITION` | tak berubah | matriks status |
| order-lifecycle-handover-N02 | negative | api | SELLER | deliver | PIN format salah, 5 salah | `400`, `422 PIN_INVALID`, `423 PIN_LOCKED` | `attempts=5`, `locked_until` | order-out |
| order-lifecycle-handover-N03 | negative | api | SELLER | dispatch/deliver | mock GPS; jarak 310 m | `403 MOCK_LOCATION_DETECTED`, `422 OUT_OF_RANGE` | tak berubah | order-preparing/out |
| order-lifecycle-handover-N04 | negative | api+web | SELLER | accept | stok 1 vs qty 2; lewat `expires_at` | `409 INSUFFICIENT_STOCK`, `409 INVALID_STATE_TRANSITION`; dialog | tak berubah | order-pending |
| order-lifecycle-handover-N05 | negative | api+web | BUYER, SELLER | reject/cancel/reissue/chat | alasan kosong, field asing, chat 301 | `400 VALIDATION_ERROR`; T13 jarak 120 m `409` | tak berubah | berbagai |
| order-lifecycle-handover-N06 | negative | android | BUYER | dialog batal | konfirmasi tanpa alasan | tombol disabled | tak berubah | order-accepted |
| order-lifecycle-handover-N07 | negative | android | SELLER | serah-terima | 5 PIN salah | teks lockout | `PIN_LOCKED` | order-out |
| order-lifecycle-handover-E01 | edge | api | BUYER | cancel | 299 s, 301 s, saat OUT 850 m, produk tanpa stok | tanpa/dengan strike, stok kembali | `stock_deducted` | order-accepted |
| order-lifecycle-handover-E02 | edge | api | SYSTEM | worker | maju 601 s, 90 mnt, 24 jam, Redis mati | `AUTO_CANCELLED`, `COMPLETED`, `is_final` | stok kembali sekali | Clock hook |
| order-lifecycle-handover-E03 | edge | api | SELLER | accept | accept ganda; stok terakhir | satu sukses, satu `VERSION_CONFLICT`/`INSUFFICIENT_STOCK` | stok ≥ 0 | 2 order |
| order-lifecycle-handover-E04 | edge | api | SELLER | deliver/reissue | PIN kedaluwarsa; override+foto | `410`, reissue 204 | `reissue_count=1` | order-out |
| order-lifecycle-handover-E05 | edge | api | SELLER | delivery-failed | 10 menit vs 16 menit | `422 DELIVERY_FAILED_TOO_EARLY` / sukses | `order_delivery_failures` | order-out |
| order-lifecycle-handover-E06 | edge | android | BUYER | daftar pesanan | matikan jaringan | banner offline | — | order-preparing |
| order-lifecycle-handover-E07 | edge | android | BUYER | PIN | `expires_at` terlewati | teks kedaluwarsa | — | order-out |
| order-lifecycle-handover-E08 | edge | android | SELLER | detail | menunggu 5 mnt | tombol gagal disabled+alasan | — | order-out |
| order-lifecycle-handover-M01 | mischief | api | BUYER, SELLER | detail/accept | IDOR | `404 NOT_FOUND` | tak berubah | order lintas akun |
| order-lifecycle-handover-M02 | mischief | api | BUYER | seller endpoint | token buyer ke `/seller/*` | `403 FORBIDDEN_ROLE` | tak berubah | — |
| order-lifecycle-handover-M03 | mischief | api | SELLER | handover | baca PIN; periksa outbox | `403`; tanpa PIN | bukti tersimpan | order-out |
| order-lifecycle-handover-M04 | mischief | api | SELLER | detail | baca nomor sebelum ACCEPTED | nomor tidak ada; ada setelah | `seller_phone_revealed` | order-pending |
| order-lifecycle-handover-M05 | mischief | web | SELLER, SUPPORT_VIEWER | `/admin/orders`, force-cancel | URL langsung; tombol | penolakan; `403` | tak berubah | — |

### Open questions
None.

## Keputusan saat apply (2026-12-06, ditetapkan agen; konsisten dengan FRD)
- `dispatch_radius_tolerance_m` = 100 m `[DERIVED]` (menutup `[VERIFY]` Gate 0); `require_handover_photo` = false, `mask_phone` = true, `strike_expiry_days` = 90 `[DERIVED]` — semua di `system_settings` (migrasi `0026_order_lifecycle.sql`, `docs/settings.md`).
- Migrasi bernomor `0026` (nomor bebas berikutnya), bukan `00xx`.
- `seller_arrived_at` diisi lewat endpoint turunan `POST /seller/orders/{id}/location` `[DERIVED]`; menjadi dasar T12 (waktu tunggu) dan T13 (jarak penjual). Posisi penjual belum diketahui saat T13 = pembatalan diizinkan.
- Pesanan dari pembeli `buyer_integrity_ok=false` tidak tampil ke penjual. Admin force-cancel hanya dari `ACCEPTED`/`PREPARING` (audit `ORDER_FORCE_CANCEL`, `cancelled_by=ADMIN`, tanpa strike).
- Endpoint turunan lain `[DERIVED]`: `/seller/orders/summary`, `/seller/orders/export.csv` (anti-injeksi rumus), `/seller/orders/stream` dan `/admin/orders/stream` (SSE; 503 bila Redis mati, klien jatuh ke polling `updated_since`).
- Chat order hanya pada status `ACCEPTED`..`DELIVERED_PAID`. `OUT_FOR_DELIVERY_OVERDUE` hanya dicatat (tidak ada transisi otomatis). Nomor penjual dibuka ke pembeli setelah `ACCEPTED` (`seller_phone`).
- Urutan `deliver`: format PIN → jarak (`OUT_OF_RANGE` sebelum PIN dinilai) → kunci → kedaluwarsa → PIN. Lima PIN salah = `423 PIN_LOCKED` 30 menit; sisa percobaan di `error.details[0].issue`.
- Salah audience di rute `/seller/*` dan `/buyer/*` = `403 FORBIDDEN_ROLE` (konvensi change sebelumnya); tes lama `auth-rbac-isolation` N08/M08 diperbarui karena `/seller/orders` kini rute nyata.
- Web penjual memakai polling 15 detik (EventSource tidak bisa mengirim header `Authorization`); aplikasi penjual memakai polling 10 detik + alarm bunyi sistem berulang selama ada pesanan `PENDING_SELLER`. Pemindai QR memakai `mobile_scanner`; pemindaian kamera nyata tidak otomatis di emulator.
- Tes E2E memundurkan timestamp di DB (bukan memajukan jam global) dan memicu job lewat `jobs.run_at`, sehingga spec berjalan paralel di project `api`.
