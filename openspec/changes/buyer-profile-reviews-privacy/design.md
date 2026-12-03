## Gate 0 decisions
### Actors and role matrix
| Role | Action | Grant/Refuse |
|---|---|---|
| BUYER | profil, notifikasi, ulasan order sendiri, ekspor data sendiri, setujui konsen | Grant |
| SELLER | ulasan, endpoint `/buyer/*` | Refuse 403 `FORBIDDEN_ROLE` |
| SELLER/BUYER | `/me/export`, `/me/consents` milik sendiri | Grant |
| SUPER_ADMIN, OPS_ADMIN | lihat dan sembunyikan ulasan | Grant |
| DISPUTE_MEDIATOR, SUPPORT_VIEWER | sembunyikan ulasan | Refuse 403 `FORBIDDEN_ROLE` (baca daftar: SUPPORT_VIEWER/MEDIATOR refuse juga [ASSUMPTION]) |

### Data model
- `reviews` (FRD §5.2): `UNIQUE(order_id)`; `is_hidden`. Agregat `stores.rating_avg`, `rating_count` dihitung ulang dari ulasan tidak tersembunyi dalam transaksi yang sama (submit, hide, unhide); tanpa ulasan: `rating_avg = NULL`, `rating_count = 0`.
- `consent_log(id, user_id, kind IN ('TOS','PRIVACY'), version, accepted_at, ip)` [DERIVED]; versi terkini di setting `tos_version`, `privacy_version` [DERIVED].
- `user_exports(id, user_id, status, object_key, expires_at, created_at)` [DERIVED]; file JSON di bucket privat, URL bertanda tangan ≤ 60 dtk (SEC-36).
- `stores.closed_at TIMESTAMPTZ` [DERIVED] untuk retensi KYC.
- Settings baru [DERIVED]: `export_cooldown_hours`, `export_file_ttl_hours`, `retention_dispute_evidence_months`, `retention_kyc_months`, `retention_audit_years`, `dpo_contact`. Nilai kebijakan 24, 24, dan 5 berasal dari FRD §7.6; `dpo_contact` [VERIFY].
- Anonimisasi `ANONYMISE_USER` [ASSUMPTION rinci]: `full_name`→"Pengguna Terhapus"; `phone_e164`→nomor acak berformat `+62` + 10 digit (indeks unik parsial mengabaikan `deleted_at`); `password_hash` acak tak terpakai; `status='DELETED'`; `fcm_token` null; refresh token dicabut; `buyer_addresses` soft-delete + teks di-scrub; snapshot `orders.recipient_*`, `address_text`, `landmark` di-scrub; titik antar diganti `store_point_snapshot`; jumlah transaksi, ulasan, strike, hash blacklist dipertahankan.

### API / contract table
| Route | Operation | Permission | Notes |
|---|---|---|---|
| PUT `/buyer/profile` | `{full_name}` | `AuthBuyer` | [DERIVED], nama 2–60 (BUY-AUTH-01 VAL) |
| PUT `/buyer/notification-settings` | `{wa_notify}` | `AuthBuyer` | [DERIVED], `buyer_profiles.wa_notify` |
| PUT `/buyer/devices/fcm` | `{fcm_token}` → 204 | `AuthBuyer` | FRD §6.5 |
| POST `/buyer/orders/{id}/review` | `{rating, comment?}` | `AuthBuyer` | status `COMPLETED`/`DELIVERED_PAID`, sekali per order |
| GET `/buyer/stores/{id}/reviews` | `cursor` | `AuthBuyer` | hanya tidak tersembunyi |
| GET `/admin/reviews`, POST `/admin/reviews/{id}/hide`, `/unhide` | moderasi | SUPER, OPS | [DERIVED] |
| GET `/me/consents`, POST `/me/consents` | `{kind, version}` | auth | [DERIVED] |
| POST `/me/export`, GET `/me/export/{id}` | ekspor | auth | [DERIVED] |
| GET `/public/config` | `min_app_version.*`, versi legal, `dpo_contact` | publik | dikonsumsi |

### Errors
| Status | Code | Message (id-ID) | Rule |
|---|---|---|---|
| 400 | `VALIDATION_ERROR` | Input tidak valid. | rating bukan 1–5, komentar > 500, nama di luar 2–60 |
| 403 | `FORBIDDEN_ROLE` | Anda tidak memiliki izin untuk tindakan ini. | peran salah |
| 403 | `CONSENT_REQUIRED` | Setujui syarat dan kebijakan privasi terbaru. | [DERIVED] versi konsen kedaluwarsa |
| 404 | `NOT_FOUND` | Data tidak ditemukan. | order/ekspor milik orang lain |
| 409 | `INVALID_STATE_TRANSITION` | Pesanan belum dapat diulas. | status belum `DELIVERED_PAID`/`COMPLETED` |
| 409 | `ALREADY_EXISTS` | Data sudah ada. | ulasan kedua |
| 410 | `EXPORT_EXPIRED` | Berkas ekspor sudah kedaluwarsa. | [DERIVED] |
| 426 | `APP_UPGRADE_REQUIRED` | Perbarui aplikasi untuk melanjutkan. | `X-App-Version` < `min_app_version.<app>` |
| 429 | `RATE_LIMITED` | Terlalu banyak permintaan. Coba lagi nanti. | ekspor dalam `export_cooldown_hours` |

### Events
- `review.created|hidden|unhidden {store_id}`: hitung ulang agregat, hapus `store:{id}:card`.
- Job `EXPORT_USER_DATA` selesai: FCM "Data Anda siap diunduh".

### Test data per scenario step
Pembeli `buyer-<uuid8>` dengan order `COMPLETED`, order `PREPARING`, order milik pembeli kedua; toko dengan 2 ulasan; admin per sub-peran; pembeli baru tanpa data; pembeli untuk anonimisasi dengan alamat dan order final; versi konsen dinaikkan lewat setting uji; `min_app_version.buyer` dan `.seller` di-set lewat fixture admin; build APK `dev` dengan `--dart-define=APP_VERSION_OVERRIDE` [DERIVED] untuk force-update.

### Design system
- Design reference (ui-ux-pro-max): (gaya bersih v3: Minimalism & Swiss + Soft UI Evolution, kartu berbayangan tanpa garis, satu aksi oranye per layar) `design-system/daridanke/MASTER.md` + `tokens.css` + mockup `design-system/daridanke/mockups.html`: tidak ada layar khusus; ikuti token dan aturan umum. Implementasi harus sesuai; selisih dengan mockup adalah FAIL, bukan kosmetik. Token Tailwind/ThemeData diturunkan dari `tokens.css`.
- Styling approach: Tailwind CSS (web admin `/admin/reviews`); tokens file: `web/tailwind.config.ts` (PROPOSED); Flutter: `ThemeData` light/dark di `lib/core/theme/`, tema pilihan disimpan lokal; shared: `Table`, `Modal`, `Badge`, `RatingStars`; reference: lihat Design reference di atas

### Pages (web)
| Role | Menu path | Route | Controls seen | Hidden | Refusal on direct URL | Tokens / components used | Breakpoints checked |
|---|---|---|---|---|---|---|---|
| SUPER, OPS | Ulasan | `/admin/reviews` | daftar, Sembunyikan/Tampilkan, alasan | menu untuk MEDIATOR/SUPPORT | 403 "Anda tidak memiliki izin untuk tindakan ini." | `Table`, `Modal`, `danger` | lg |

### Screens (mobile only)
| Platform | Role | Screen | Element ids (testID / accessibilityId) | States (empty/loading/error) | Hidden / refused | Permissions | Offline behaviour |
|---|---|---|---|---|---|---|---|
| android | BUYER | Profil | `profile_name_input`, `profile_save`, `profile_notif_wa_toggle`, `profile_theme_dark`, `profile_help`, `profile_version`, `profile_export_request` | loading, error | n/a | `POST_NOTIFICATIONS` | aksi ubah butuh online (banner) |
| android | BUYER | Bantuan | `help_dpo_contact`, `help_faq_list` | kosong bila kontak belum diisi | n/a | none | konten terakhir tersimpan |
| android | BUYER | Beri ulasan | `review_rating_star_1`…`review_rating_star_5`, `review_comment`, `review_submit` | error kolom | tombol hilang bila sudah diulas | none | butuh online |
| android | BUYER | Persetujuan | `consent_screen`, `consent_accept` | n/a | non-dismissible | none | butuh online |
| android | BUYER, SELLER | Force-update | `force_update_screen`, `force_update_cta` | n/a | non-dismissible | none | tetap tampil |

### Device journey (mobile only)
1. Pembeli membuka Profil di android, mengubah nama, harus melihat nama baru setelah simpan.
2. Pembeli menyalakan notifikasi WA dan membuka Bantuan, harus melihat `help_dpo_contact`.
3. Pembeli membuka order selesai, memberi 4 bintang + komentar, harus melihat ulasan terkirim dan tombol ulasan hilang.
4. Setelah versi konsen dinaikkan, pembeli membuka app, harus melihat `consent_screen` dan baru dapat lanjut setelah `consent_accept`.
5. Dengan versi app di bawah minimum, kedua APK harus menampilkan `force_update_screen` tanpa akses fitur.
6. Pembeli memilih tema gelap, menutup dan membuka ulang app, harus tetap gelap.

### Build & release (mobile only)
| Flavor / scheme | App id | Backend URL | Signing source | Artifact (APK/AAB) | Channel (internal / store / TestFlight) |
|---|---|---|---|---|---|
| dev | `com.daridanke.buyer` | throwaway via `--dart-define` | debug keystore | `mobile-buyer/build/app/outputs/flutter-apk/app-dev-debug.apk` TODO(verify) | lokal/CI |
| dev | `com.daridanke.seller` | throwaway | debug keystore | `mobile-seller/build/app/outputs/flutter-apk/app-dev-debug.apk` TODO(verify) | lokal/CI |
| prod | kedua app id | prod | CI secret `buyer.jks` / `seller.jks` | AAB | Play internal at owner's go |

### Browser journey
1. OPS_ADMIN membuka `/admin/reviews`, menyembunyikan ulasan, harus melihat statusnya "Tersembunyi" dan rating toko turun sesuai (dicek via request).
2. DISPUTE_MEDIATOR membuka `/admin/reviews` langsung, harus melihat penolakan.

### E2E scenarios
| Id | Type | Platform | Role | Page / screen | Steps | Expected (what the user sees) | API/DB state | Data |
|---|---|---|---|---|---|---|---|---|
| buyer-profile-reviews-privacy-C01 | common | android | BUYER | Profil | ubah nama, simpan | nama baru | `full_name` berubah | buyer |
| buyer-profile-reviews-privacy-C02 | common | android | BUYER | Profil | toggle WA | toggle aktif | `wa_notify=true`, FCM terdaftar | buyer |
| buyer-profile-reviews-privacy-C03 | common | android | BUYER | Beri ulasan | 4 bintang + komentar | "Ulasan terkirim" | `reviews` +1, agregat | order COMPLETED |
| buyer-profile-reviews-privacy-C04 | common | web | OPS | `/admin/reviews` | sembunyikan | status "Tersembunyi" | agregat dihitung ulang | 2 ulasan |
| buyer-profile-reviews-privacy-C05 | common | api | BUYER | POST/GET export | minta, ambil | JSON hanya data sendiri | `user_exports` | buyer |
| buyer-profile-reviews-privacy-C06 | common | android | BUYER | Force-update | versi < min | `force_update_screen` | n/a | min_version |
| buyer-profile-reviews-privacy-C07 | common | android | SELLER | Force-update | versi < min | `force_update_screen` | n/a | min_version |
| buyer-profile-reviews-privacy-C08 | common | android | BUYER | Persetujuan | versi naik, setujui | lanjut ke beranda | `consent_log` +1 | versi baru |
| buyer-profile-reviews-privacy-C09 | common | android | BUYER | Bantuan | buka | kontak DPO tampil | n/a | `dpo_contact` |
| buyer-profile-reviews-privacy-C10 | common | api | SYSTEM | job anonimisasi | jalankan `jobs:run-once` | data pribadi ter-scrub | users, orders, alamat | buyer hapus |
| buyer-profile-reviews-privacy-N01 | negative | api | BUYER | POST review | rating 0 / komentar 501 | 400 `VALIDATION_ERROR` | tidak ada baris | order |
| buyer-profile-reviews-privacy-N02 | negative | api | BUYER | POST review | order `PREPARING` | 409 `INVALID_STATE_TRANSITION` | tidak ada baris | order |
| buyer-profile-reviews-privacy-N03 | negative | api | BUYER | POST review | kedua kali | 409 `ALREADY_EXISTS` | satu baris | order |
| buyer-profile-reviews-privacy-N04 | negative | api | BUYER | POST review | order pembeli lain | 404 `NOT_FOUND` | tidak ada baris | 2 buyer |
| buyer-profile-reviews-privacy-N05 | negative | api | BUYER | POST export | kedua dalam cooldown | 429 `RATE_LIMITED` | satu ekspor | buyer |
| buyer-profile-reviews-privacy-N06 | negative | api | BUYER | PUT profile | nama 1 karakter | 400 `VALIDATION_ERROR` | tidak berubah | buyer |
| buyer-profile-reviews-privacy-N07 | negative | api | BUYER | GET /buyer/orders | konsen kedaluwarsa | 403 `CONSENT_REQUIRED` | n/a | versi naik |
| buyer-profile-reviews-privacy-E01 | edge | api | BUYER | POST review | komentar berisi HTML/kontrol | disimpan tersanitasi | komentar bersih | order |
| buyer-profile-reviews-privacy-E02 | edge | api | BUYER | GET reviews | ulasan tersembunyi | tidak muncul | n/a | ulasan hidden |
| buyer-profile-reviews-privacy-E03 | edge | api | OPS | hide | ulasan terakhir | `rating_avg` null, count 0 | agregat | 1 ulasan |
| buyer-profile-reviews-privacy-E04 | edge | api | BUYER | GET apa saja | versi sama dengan minimum | diizinkan | n/a | min_version |
| buyer-profile-reviews-privacy-E05 | edge | api | SYSTEM | anonimisasi | jalan dua kali | hasil sama | idempotent | buyer hapus |
| buyer-profile-reviews-privacy-E06 | edge | api | BUYER | POST export | pembeli baru | array kosong | n/a | buyer baru |
| buyer-profile-reviews-privacy-E07 | edge | android | BUYER | Profil | tema gelap, mulai ulang | tetap gelap | lokal | buyer |
| buyer-profile-reviews-privacy-E08 | edge | api | BUYER | discovery | GPS wajar | tidak ada baris lokasi baru | `gps_integrity_events` tetap | buyer |
| buyer-profile-reviews-privacy-M01 | mischief | api | SELLER token | POST review | panggil | 403 `FORBIDDEN_ROLE` | tidak ada baris | seller |
| buyer-profile-reviews-privacy-M02 | mischief | web | MEDIATOR | `/admin/reviews` | buka/hide | 403 `FORBIDDEN_ROLE` | tidak berubah | ulasan |
| buyer-profile-reviews-privacy-M03 | mischief | api | BUYER | GET export | id milik pembeli lain | 404 `NOT_FOUND` | n/a | 2 buyer |
| buyer-profile-reviews-privacy-M04 | mischief | api | BUYER | request apa saja | `X-App-Version` lama | 426 `APP_UPGRADE_REQUIRED` | tidak berubah | min_version |
| buyer-profile-reviews-privacy-M05 | mischief | api | BUYER | GET export | berkas lewat TTL | 410 `EXPORT_EXPIRED` | n/a | ekspor basi |

Test file: `e2e/tests/buyer-profile-reviews-privacy/<id>.spec.ts` (web/api); `.maestro/flows/buyer-profile-reviews-privacy/<id>.yaml` (android: C01, C02, C03, C06, C07, C08, C09, E07; appId `com.daridanke.buyer`, C07 `com.daridanke.seller`).

### Open questions
None.
