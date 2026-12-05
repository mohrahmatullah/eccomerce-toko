## Gate 0 decisions

### Actors and role matrix
| Role | Action | Grant/Refuse |
|---|---|---|
| SYSTEM (worker) | Menjalankan job, mengirim outbox | Grant |
| Meta (webhook) | `POST /webhooks/whatsapp` dengan signature valid | Grant; selain itu `401 UNAUTHENTICATED` |
| BUYER, SELLER | Daftar FCM/web push milik sendiri | Grant; `/admin/*` Refuse `403 FORBIDDEN_ROLE` |
| SUPPORT_VIEWER | Baca log notifikasi | Grant; retry/template Refuse `403` |
| OPS_ADMIN, SUPER_ADMIN | Baca, retry, kelola template | Grant |
| DISPUTE_MEDIATOR | Baca log | Grant; retry/template Refuse `403` (matriks §2.2: template hanya OPS/SUPER) |

### Data model
Tabel FRD §5.2: `jobs` (`dedupe_key` unik, `attempts`, `locked_at`), `notification_outbox`, `wa_templates`. Tambahan `[DERIVED]`: `wa_opt_outs(phone_hash BYTEA PK, created_at)` untuk STOP; `notification_outbox.channel` memakai nilai tambahan `WEBPUSH` (enum `notif_channel` ditambah lewat migrasi); `web_push_subscriptions(id, user_id, endpoint, p256dh, auth, created_at)`. Tipe job `FINALIZE_DELIVERY_FAILED` ditambah `[DERIVED]` (T21).
Pengaturan dipakai: `seller_response_timeout_sec`, `wa_templates.*`, `maintenance_mode`. Konfigurasi env: `WA_APP_SECRET`, `WA_VERIFY_TOKEN`, `WA_PHONE_NUMBER_ID`, `WA_ACCESS_TOKEN`, `FCM_*`, `VAPID_*` (tidak di repo).

### API / contract table
| Route | Operation | Permission | Notes |
|---|---|---|---|
| GET `/webhooks/whatsapp` | verifikasi `hub.verify_token` | publik | balas `hub.challenge` |
| POST `/webhooks/whatsapp` | status + pesan masuk | signature `X-Hub-Signature-256` | 200 < 2 dtk, proses async, 600/mnt |
| GET `/admin/notifications` | log outbox | semua admin baca | filter `order_id`, `phone`, `status`, `channel`, `cursor` |
| POST `/admin/notifications/{id}/retry` | kirim ulang | OPS+ | hanya `FAILED` |
| GET/POST/PUT `/admin/wa-templates` | kelola template | OPS+ (SUPER) | validasi variabel; `POST /admin/wa-templates/{name}/test` `[DERIVED]` |
| PUT `/buyer/devices/fcm`, `/seller/devices/fcm` | simpan token | Auth role | 204 |
| POST `/seller/web-push/subscribe` | langganan | AuthSeller | |
| GET `/o/{short_code}` | deep link | publik, redirect login | tanpa token |
| (test only) POST `/__test__/clock/advance` | majukan Clock | `E2E_TEST_HOOKS=1` | selain itu 404 |

### Errors
| Status | Code | Message | Rule |
|---|---|---|---|
| 400 | `VALIDATION_ERROR` | Input tidak valid. | token FCM kosong; variabel template tidak cocok |
| 401 | `UNAUTHENTICATED` | Tanda tangan tidak valid. | signature webhook salah/hilang |
| 403 | `FORBIDDEN_ROLE` | Anda tidak berhak mengakses ini. | peran salah; `hub.verify_token` salah memakai pesan "Verifikasi webhook gagal." |
| 404 | `NOT_FOUND` | Data tidak ditemukan. | hook uji nonaktif; pesanan bukan milik |
| 429 | `RATE_LIMITED` | Terlalu banyak permintaan. | webhook > 600/mnt |

### Events
`order.status_changed` → outbox rows (dikonsumsi di sini). `notification.failed_by_platform` → pengecualian adil. Metrik: `outbox_queue_depth`, `job_lag_seconds`, `wa_failure_ratio`, `job_failed_total`.

### Test data per scenario step
Stub Meta (`wa-stub`) dan stub FCM berjalan di compose uji dan memberi hasil terprogram (sukses, 500, error 131026). Fixture: `seller-A` (nomor +628111000001, `last_seen_at` dapat diatur), `buyer-A` (`wa_notify` true/false), `order-pending` dengan `expires_at` = `created_at`+600 s, `admin-ops`, `admin-viewer`, `admin-mediator`. Tiap skenario membuat order dan baris outbox unik.

### Design system
- Design reference (ui-ux-pro-max): (gaya bersih v3: Minimalism & Swiss + Soft UI Evolution, kartu berbayangan tanpa garis, satu aksi oranye per layar) `design-system/daridanke/MASTER.md` + `tokens.css` + mockup `design-system/daridanke/mockups.html`: tidak ada layar khusus; ikuti token dan aturan umum. Implementasi harus sesuai; selisih dengan mockup adalah FAIL, bukan kosmetik. Token Tailwind/ThemeData diturunkan dari `tokens.css`.
- Styling approach: Tailwind CSS (web), `ThemeData` (Flutter); tokens file: `web/tailwind.config.ts` (PROPOSED); shared components: `Table`, `Badge`, `Modal`, `Input`; reference: lihat Design reference di atas

### Pages (web)
| Role | Menu path | Route | Controls seen | Hidden | Refusal on direct URL | Tokens / components used | Breakpoints checked |
|---|---|---|---|---|---|---|---|
| OPS_ADMIN | Notifikasi | `/admin/notifications` | filter, tabel status badge, Kirim ulang, kartu kesehatan gateway | — | seller/buyer → "Anda tidak berhak mengakses halaman ini." | `Table`, `Badge` (token warna status: sukses/gagal/antre) | 768, 1280 |
| SUPPORT_VIEWER, DISPUTE_MEDIATOR | Notifikasi | `/admin/notifications` | filter, tabel | Kirim ulang | idem | `Table`, `Badge` | 768, 1280 |
| OPS_ADMIN, SUPER_ADMIN | Template WA | `/admin/wa-templates` | daftar, form, pratinjau, Uji kirim | — | SUPPORT_VIEWER/MEDIATOR → penolakan | `Input`, `Modal` | 768, 1280 |
| SELLER (publik→login) | tautan WA | `/o/[short_code]` | redirect login | — | order toko lain → "Pesanan tidak ditemukan." | halaman login `Input`, `Button` | 360 |

### Screens (mobile only)
| Platform | Role | Screen | Element ids (testID / accessibilityId) | States (empty/loading/error) | Hidden / refused | Permissions | Offline behaviour |
|---|---|---|---|---|---|---|---|
| android | BUYER, SELLER | Tanpa layar baru (hanya `fcm_service.dart`, channel `new_order_alarm`, registrasi token) | — | — | — | `POST_NOTIFICATIONS` | pendaftaran token diulang saat online |
Layar alarm dan pengaturan notifikasi dimiliki `order-lifecycle-handover-C03` dan `seller-landing-dashboard`/`buyer-profile-reviews-privacy`.

### Device journey (mobile only)
1. SELLER (android) memberi izin notifikasi saat pertama login, harus melihat channel `new_order_alarm` aktif di pengaturan sistem; token FCM terdaftar di server (dites via `PUT /seller/devices/fcm` di C01).

### Build & release (mobile only)
| Flavor / scheme | App id | Backend URL | Signing source | Artifact (APK/AAB) | Channel (internal / store / TestFlight) |
|---|---|---|---|---|---|
| dev | `com.daridanke.buyer` / `com.daridanke.seller` | `--dart-define=API_BASE_URL` | debug keystore | APK debug `TODO(verify)` | emulator |
| prod | idem | prod | CI secret `buyer.jks` / `seller.jks`; `google-services.json` dari CI | AAB | Play internal (aksi owner) |

### Browser journey
1. OPS_ADMIN membuka `/admin/notifications`, memfilter `FAILED`, menekan Kirim ulang, harus melihat status `Antre` lalu `Terkirim`.
2. OPS_ADMIN membuka `/admin/wa-templates`, mengubah template, menekan Uji kirim, harus melihat pratinjau dan pesan "Terkirim ke nomor admin".
3. SELLER membuka tautan `/o/AbC123` tanpa sesi, harus melihat halaman login lalu detail pesanan.
4. SUPPORT_VIEWER membuka `/admin/notifications`, harus melihat tabel tanpa tombol Kirim ulang.

### E2E scenarios
| Id | Type | Platform (web/android/ios) | Role | Page / screen | Steps | Expected (what the user sees) | API/DB state | Data |
|---|---|---|---|---|---|---|---|---|
| notifications-worker-C01 | common | api | SYSTEM, BUYER | — | buat order → worker → webhook delivered | log DELIVERED; payload alarm FCM; web push entry | outbox 3 baris | order-pending |
| notifications-worker-C02 | common | web | OPS_ADMIN | `/admin/notifications` | filter FAILED, Kirim ulang | status berubah | outbox `QUEUED→SENT` | outbox FAILED |
| notifications-worker-C03 | common | web | OPS_ADMIN | `/admin/wa-templates` | ubah, pratinjau, uji kirim | pratinjau + "Terkirim" | audit +1 | template |
| notifications-worker-C04 | common | api | SYSTEM | — | Clock +181/+421/+601 s | 2 pengingat lalu AUTO_CANCELLED; skip bila diterima | jobs DONE/SKIPPED | order-pending |
| notifications-worker-C05 | common | web | SELLER | `/o/[short_code]` | buka tautan tanpa sesi, login | login lalu detail | — | order-pending |
| notifications-worker-N01 | negative | api | Meta | webhook POST | signature salah/hilang | `401` | outbox tak berubah | payload |
| notifications-worker-N02 | negative | api | publik | webhook GET | token salah | `403` | — | — |
| notifications-worker-N03 | negative | api | OPS_ADMIN, SELLER | wa-templates, devices | `{{9}}`; FCM kosong | `400 VALIDATION_ERROR` | tak berubah | template |
| notifications-worker-N04 | negative | api | Meta | webhook POST | balasan "1" | pesan bantuan, order tetap | status sama | order-pending |
| notifications-worker-N05 | negative | api | SYSTEM | runner | handler gagal 8x; tipe tak dikenal | `FAILED` + metrik | `attempts=8` | job uji |
| notifications-worker-E01 | edge | api | Meta | webhook POST | replay payload sama | update sekali | `delivered_at` tetap | payload |
| notifications-worker-E02 | edge | api | SYSTEM | runner | WA+FCM gagal, last_seen 20 s; 10 mnt | +5 mnt sekali; tanpa strike | `cancel_reason=PLATFORM_NOTIFY_FAILURE` | seller last_seen |
| notifications-worker-E03 | edge | api | SYSTEM | runner | 2 worker, 100 job | tiap job sekali | tak ada RUNNING | 100 job |
| notifications-worker-E04 | edge | api | Meta | webhook POST | "STOP" | pesan non-auth ditahan | `wa_opt_outs` | nomor |
| notifications-worker-E05 | edge | api | SYSTEM | outbox | rollback; 131026; WA 500 semua | FCM sukses, WA FAILED retry | metrik gagal naik | stub |
| notifications-worker-E06 | edge | api | BUYER | notifikasi | `wa_notify=false` | hanya FCM | 1 baris | buyer-A |
| notifications-worker-M01 | mischief | api | BUYER, SELLER | `/admin/*` | token salah peran | `403 FORBIDDEN_ROLE` | tak berubah | — |
| notifications-worker-M02 | mischief | api | Meta | webhook POST | teks "ACCEPT DDK-…" bertanda tangan | tidak ada aksi | status sama | order-pending |
| notifications-worker-M03 | mischief | api | SYSTEM | outbox | pindai params untuk PIN/nomor | tidak ada | — | order-out |
| notifications-worker-M04 | mischief | web | SUPPORT_VIEWER, SELLER | `/admin/notifications`, hook uji | tombol retry; URL langsung; hook uji prod | `403`/penolakan/`404` | tak berubah | — |
| notifications-worker-M05 | mischief | web | SELLER B | `/o/[short_code]` | tautan toko A; `?token=` | "Pesanan tidak ditemukan." | tak berubah | order toko A |

### Open questions
None.

## Implementation notes (2026-12-05)

Keputusan yang diambil saat implementasi (tidak mengubah kontrak FRD):

- **Token salah-aplikasi di `/admin/*`** tetap `403 AUDIENCE_MISMATCH` (perilaku auth-rbac-isolation), bukan `FORBIDDEN_ROLE` seperti tertulis pada skenario M01. Peran admin yang kurang izin memang `FORBIDDEN_ROLE`.
- **Izin baru** `Permission::RetryNotification` (OPS_ADMIN, SUPER_ADMIN); daftar template memakai `ViewNotificationLog`, ubah/uji template memakai `ManageCatalogMeta`.
- **Setting [DERIVED]** (migrasi `0016`, skema `settings_schema`): `seller_notify_extension_sec=300`, `seller_notify_last_seen_sec=60`, `strike_seller_auto_cancel_days=30`.
- **Sinyal admin pada pengecualian adil** = counter `platform_notify_failure_total` + log peringatan, bukan notifikasi terpisah.
- **FCM**: token akses OAuth2 statis dari env (`FCM_ACCESS_TOKEN`); penukaran akun layanan `TODO(verify)` saat deploy (10.x). **Web Push**: VAPID ES256 tanpa payload.
- **Hook jam**: `OffsetClock` (offset proses-lebar) bersama oleh API dan worker mode `all`; aktif hanya dengan `E2E_TEST_HOOKS=1`, ditolak bila `APP_ENV=prod`.
- **Opt-out STOP** disimpan sebagai `sha256` nomor E.164 (`wa_opt_outs.phone_hash`); template kategori AUTHENTICATION (OTP) tidak ditahan.
- **Webhook**: HMAC dihitung atas body mentah, pemrosesan di task terpisah (200 segera), status hanya maju dan idempoten; balasan bantuan memakai teks bebas dalam jendela layanan.
- **Kontrak ke change order**: order baru memanggil `db::order_notify::order_created` dan `worker::timers::schedule_seller_timers` di dalam transaksi pembuatan order; transisi sistem lewat `db::orders::apply_system_transition` (diperluas oleh `OrderStateMachine` penuh nanti).
- **Preferensi WA pembeli**: `PUT /buyer/notification-preferences` [DERIVED].
