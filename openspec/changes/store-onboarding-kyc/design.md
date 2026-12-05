## Gate 0 decisions
### Actors and role matrix
| Role | Action | Grant/Refuse |
|---|---|---|
| SELLER | wizard, draft, pengaturan toko, heartbeat | Grant (toko sendiri saja) |
| BUYER | semua endpoint `/seller/*` | Refuse 403 `FORBIDDEN_ROLE` |
| OPS_ADMIN, SUPER_ADMIN | approve/reject/suspend/activate, approval lokasi, lihat KYC | Grant |
| DISPUTE_MEDIATOR, SUPPORT_VIEWER | aksi mutasi toko | Refuse 403 `FORBIDDEN_ROLE` (SUPPORT_VIEWER dan MEDIATOR tidak ada di §2.2 untuk approve toko) |
| SYSTEM | auto-tutup toko, penanda offline | Grant |

### Data model
Tabel dari FRD §5.2: `stores` (termasuk `pending_location`, `location_changed_at`, `ktp_hash`, `ktp_last4`, `ktp_enc`, `last_seen_at`, `status`, `status_reason`, `approved_by`, `approved_at`, kolom fee), `store_hours`, `store_documents`, `media_files`, `service_areas`. Tambahan `[DERIVED]`: `store_onboarding_drafts(owner_id PK, step SMALLINT, data JSONB, updated_at)` untuk draft wizard; `stores.consecutive_missed_orders INT` untuk auto-tutup; setting `store_location_change_cooldown_days`=30, `seller_offline_after_min`=120 (ditutup, A10), `auto_close_after_missed_orders`=2.
Migrasi: `0019_store_onboarding.sql` (drafts, `consecutive_missed_orders`), `0020_store_location_change.sql` (setting cooldown, `location_requested_at`), `0021_store_notify_phones.sql`, `0022_store_auto_close.sql` (`auto_closed_at`); nomor 0030 di rencana awal tidak dipakai karena urutan migrasi berjalan.

### Keputusan `[VERIFY]` yang ditutup (Gate 0)
- **A5 kode provinsi NIK:** v1 memvalidasi 16 digit, kode provinsi dikenal (11-19, 21, 31-36, 51-53, 61-65, 71-76, 81-82, 91-96; sumber: kode wilayah Dukcapil), tanggal lahir 01-31 (perempuan +40) dan bulan 01-12. Tanpa verifikasi eksternal. Dikunci di `domain/store_rules.rs` dan `tests/store_rules.rs`.
- **A10 `seller_offline_after_min`:** 120 menit, `[DERIVED]` di `system_settings` (seed `9000_seed`), dibaca dari setting, bukan literal.

### API / contract table
| Route | Operation | Permission | Notes |
|---|---|---|---|
| POST /seller/store/onboarding | kirim wizard + `media_ids` + `location` + GPS | AuthSeller | hasil `PENDING_REVIEW` |
| GET/PUT /seller/store | profil, moderasi ringan | AuthSeller | perubahan foto/deskripsi/kontak masuk antrean moderasi |
| PUT /seller/store/location | ajukan lokasi baru | AuthSeller | cooldown 30 hari, GPS asli |
| PUT /seller/store/radius | radius | AuthSeller | batas global |
| PUT /seller/store/open | buka/tutup, `closed_until` | AuthSeller | |
| PUT /seller/store/hours | jam per hari | AuthSeller | tanpa tumpang tindih |
| PUT /seller/store/delivery-fee | fee, min order, prep | AuthSeller | |
| POST /seller/heartbeat | heartbeat | AuthSeller | 204, Redis dulu |
| GET /admin/stores, /{id} | daftar, detail | OPS+ (baca: semua admin) | |
| POST /admin/stores/{id}/approve, reject, suspend, activate | keputusan | OPS+ | `{reason, until?}` |
| POST /admin/stores/{id}/location/approve, reject | lokasi | OPS+ | |
| GET /admin/stores/{id}/documents/{doc_id}/url | URL 60 dtk | OPS+ | audit |

### Errors
| Status | Code | Message | Rule |
|---|---|---|---|
| 400 | VALIDATION_ERROR | Radius harus antara batas minimum dan maksimum. | radius di luar batas global |
| 400 | VALIDATION_ERROR | Alasan wajib diisi. | reject/suspend tanpa alasan |
| 400 | VALIDATION_ERROR | Jam operasional tidak boleh tumpang tindih. | store_hours |
| 400 | VALIDATION_ERROR | Tarif ongkir bertingkat tidak valid. | tier |
| 400 | VALIDATION_ERROR | Field tidak dikenal. | `deny_unknown_fields` |
| 403 | FORBIDDEN_ROLE | Anda tidak memiliki akses. | role salah |
| 403 | MOCK_LOCATION_DETECTED | Matikan aplikasi lokasi palsu. | titik toko dari APK |
| 409 | ALREADY_EXISTS | KTP sudah terdaftar pada toko lain. / Maksimal 2 nomor tambahan. | `ktp_hash` unik; staf ≤ 2 [DERIVED] |
| 409 | LOCATION_CHANGE_COOLDOWN | Lokasi toko hanya dapat diubah sekali dalam 30 hari. | [DERIVED] |
| 422 | OUT_OF_SERVICE_AREA | Lokasi toko di luar wilayah layanan. | status 422 [DERIVED] |

### Events
Outbox: `toko_disetujui`, `toko_ditolak` (template WA, FRD §SYS-02). Pub/Sub: `ch:orders:admin` tidak dipakai. Cache invalidasi: `store:{id}:card`, `store:{id}:open`.

### Test data per scenario step
- Penjual unik per tes: `seller_<uuid8>` nomor `+62812<7 digit acak>`; KTP uji 16 digit dengan kode provinsi valid `[VERIFY]`; foto uji 3 PNG kecil (<5 MB) di `e2e/fixtures/kyc/`.
- `service_areas`: satu poligon uji "Jakarta Pusat"; titik dalam: -6.1865,106.8341; titik luar: -7.2575,112.7521.
- Admin: OPS_ADMIN, SUPPORT_VIEWER, SUPER_ADMIN di seed e2e (TOTP uji tetap).
- Toko `PENDING_REVIEW` siap review dibuat lewat fixture API untuk tes admin.

### Design system
- Design reference (ui-ux-pro-max): (gaya bersih v3: Minimalism & Swiss + Soft UI Evolution, kartu berbayangan tanpa garis, satu aksi oranye per layar) `design-system/daridanke/MASTER.md` + `tokens.css` + mockup `design-system/daridanke/mockups.html`: APK Penjual layar 4 (radius dan jam buka). Implementasi harus sesuai; selisih dengan mockup adalah FAIL, bukan kosmetik. Token Tailwind/ThemeData diturunkan dari `tokens.css`. ADM-STO-01 memakai tabel Web Admin 2 (dokumen KYC, aksi Tinjau/Setujui). Sidebar admin hijau tua (`--sidebar-*` di tokens.css), top bar dengan breadcrumb dan avatar.
- Styling approach: Tailwind CSS (web), `ThemeData` (Flutter); tokens file: `web/tailwind.config.ts`, `mobile-seller/lib/core/theme/`; shared components: Button, Input, Modal, Table, Badge, Stepper, MapPicker, RadiusCircle (FRD §8.4); reference: lihat Design reference di atas
### Pages (web)
| Role | Menu path | Route | Controls seen | Hidden | Refusal on direct URL | Tokens / components used | Breakpoints checked |
|---|---|---|---|---|---|---|---|
| SELLER (belum login) | Landing → Daftar | /seller/register | Stepper 4 langkah, MapPicker, upload KYC, tombol Kirim | menu dashboard | n/a | Stepper, MapPicker, Input, Button; token `primary`, `danger` | sm, md |
| SELLER | Toko → Radius/Jam/Ongkir/Lokasi | /seller/store/radius, /hours, /fee, /location, /notifications | slider radius, RadiusCircle, toggle buka, tabel jam, form tier | menu admin | halaman admin → 403 | Input, Badge, RadiusCircle | sm, md |
| OPS_ADMIN/SUPER_ADMIN | Toko | /admin/stores, /admin/stores/[id] | filter status, Setujui/Tolak/Suspend/Aktifkan, penampil KYC, tombol approval lokasi, panel performa | tombol aksi untuk SUPPORT_VIEWER/MEDIATOR | 403 halaman "Anda tidak memiliki akses." | Table, Badge, Modal | md, lg |
### Screens (mobile only)
| Platform | Role | Screen | Element ids | States | Hidden / refused | Permissions | Offline behaviour |
|---|---|---|---|---|---|---|---|
| android | SELLER | Wizard langkah 1–4 | `reg_phone`, `reg_otp`, `reg_next`, `reg_store_name`, `reg_use_my_location`, `reg_radius`, `reg_kyc_ktp`, `reg_submit` | loading, error, draft-resume | mock location ditolak | ACCESS_FINE_LOCATION, CAMERA | draft tersimpan lokal; kirim butuh online |
| android | SELLER | Status review | `review_status_pending`, `review_status_rejected` | pending, rejected + alasan | produk tidak tampil ke pembeli | - | cache status terakhir + banner |
| android | SELLER | Pengaturan toko | `store_radius_input`, `store_open_toggle`, `store_fee_mode`, `store_save` | loading, error | - | - | mutasi butuh online |
### Device journey (mobile only)
1. Calon penjual membuka APK Penjual, melihat landing, tap Daftar (android), langkah 1–4 diisi, harus melihat "Menunggu verifikasi" (`review_status_pending`).
### Build & release (mobile only)
| Flavor / scheme | App id | Backend URL | Signing source | Artifact | Channel |
|---|---|---|---|---|---|
| dev | com.daridanke.seller | `--dart-define=API_BASE_URL` (backend throwaway) | debug keystore | APK debug | lokal/emulator |
| prod | com.daridanke.seller | prod | CI secret `seller.jks` | AAB | Play internal (at owner's go) |
### Browser journey
1. Penjual membuka /seller/register, mengisi 4 langkah, harus melihat halaman status "Menunggu verifikasi".
2. OPS_ADMIN membuka /admin/stores, filter `PENDING_REVIEW`, membuka detail, melihat KYC bergambar watermark, menekan Setujui, harus melihat status `ACTIVE`.
3. Penjual membuka /seller/store/radius, mengubah radius, harus melihat lingkaran baru dan toast "Radius disimpan".
### E2E scenarios
| Id | Type | Platform | Role | Page / screen | Steps | Expected | API/DB state | Data |
|---|---|---|---|---|---|---|---|---|
| store-onboarding-kyc-C01 | common | web | SELLER | /seller/register | wizard 1–4 | "Menunggu verifikasi" | stores.status=PENDING_REVIEW | seller unik, KYC fixture |
| store-onboarding-kyc-C02 | common | android | SELLER | wizard APK | wizard 1–4 | `review_status_pending` | PENDING_REVIEW | seller unik |
| store-onboarding-kyc-C03 | common | api | SELLER/ADMIN | API | onboarding lalu GET admin | NIK hanya 4 digit | ktp_enc terisi | seller unik |
| store-onboarding-kyc-C04 | common | web | SELLER | /seller/store/radius | ubah radius | toast sukses | delivery_radius_m berubah | toko ACTIVE |
| store-onboarding-kyc-C05 | common | web | SELLER | /seller/store | tutup toko | badge Tutup | is_open_manual=false | toko ACTIVE |
| store-onboarding-kyc-C06 | common | web | SELLER | /seller/store/fee | simpan tier | tier tampil | fee_tiers tersimpan | toko ACTIVE |
| store-onboarding-kyc-C07 | common | web | SELLER | /seller/store/location | ajukan lokasi | "Menunggu persetujuan" | pending_location terisi | toko ACTIVE |
| store-onboarding-kyc-C08 | common | web | OPS_ADMIN | /admin/stores/[id] | Setujui | status ACTIVE | audit log + outbox | toko PENDING |
| store-onboarding-kyc-C09 | common | web | OPS_ADMIN | detail KYC | buka KTP | gambar + watermark | audit akses | toko PENDING |
| store-onboarding-kyc-C10 | common | web | OPS_ADMIN | detail toko | setujui lokasi | lokasi berganti | location=pending | pending_location ada |
| store-onboarding-kyc-N01 | negative | api | SELLER | API | radius di luar batas | 400 pesan radius | draft tak berubah | draft |
| store-onboarding-kyc-N02 | negative | api | SELLER | API | KTP duplikat | 409 ALREADY_EXISTS | tak ada toko baru | KTP sama |
| store-onboarding-kyc-N03 | negative | web | SELLER | langkah 4 | tanpa selfie | "Lengkapi semua dokumen KYC." | DRAFT | draft |
| store-onboarding-kyc-N04 | negative | api | SELLER | API | titik luar area | 422 OUT_OF_SERVICE_AREA | tak tersimpan | titik luar |
| store-onboarding-kyc-N05 | negative | api | SELLER | API | radius > max | 400 | radius lama | toko ACTIVE |
| store-onboarding-kyc-N06 | negative | api | SELLER | API | tier tak valid | 400 | tak berubah | toko ACTIVE |
| store-onboarding-kyc-N07 | negative | api | SELLER | API | lokasi ke-2 | 409 LOCATION_CHANGE_COOLDOWN | pending tetap | toko dgn location_changed_at |
| store-onboarding-kyc-N08 | negative | web | OPS_ADMIN | modal Tolak | alasan kosong | "Alasan wajib diisi." | status tetap | toko PENDING |
| store-onboarding-kyc-E01 | edge | web | SELLER | wizard | putus lalu login | resume langkah 3 | draft step=3 | draft |
| store-onboarding-kyc-E02 | edge | api | SELLER | API | jam tumpang tindih | 400 | jam lama | toko ACTIVE |
| store-onboarding-kyc-E03 | edge | api | SYSTEM | API | 2 order AUTO_CANCELLED | toko tutup + peringatan | is_open_manual=false | 2 order timeout |
| store-onboarding-kyc-E04 | edge | api | SELLER | API | staf ke-3 | 409 | daftar tetap 2 | 2 staf |
| store-onboarding-kyc-E05 | edge | api | SELLER | API | tanpa heartbeat | badge offline | last_seen lama | toko buka |
| store-onboarding-kyc-E06 | edge | web | SELLER | wizard | ajukan ulang setelah REJECTED | PENDING_REVIEW | alasan lama di riwayat | toko REJECTED |
| store-onboarding-kyc-M01 | mischief | api | BUYER | API | token buyer ke onboarding | 403 FORBIDDEN_ROLE | tak berubah | token buyer |
| store-onboarding-kyc-M02 | mischief | api | SELLER | API | kirim delivery_fee | 400 Field tidak dikenal | tak berubah | toko ACTIVE |
| store-onboarding-kyc-M03 | mischief | web | SUPPORT_VIEWER | /admin/stores/[id] | klik/URL approve | tombol hilang, 403 | status tetap | toko PENDING |
| store-onboarding-kyc-M04 | mischief | api | OPS_ADMIN | API | URL KYC kedaluwarsa | akses ditolak | - | URL lama |
| store-onboarding-kyc-M05 | mischief | api | OPS_ADMIN | API | suspend dgn order berjalan | order tetap jalan | store SUSPENDED | order ACCEPTED |
### Open questions
None.
