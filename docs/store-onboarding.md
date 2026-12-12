# Onboarding toko dan KYC (store-onboarding-kyc)

Rujukan: FRD SEL-AUTH-01, G11, §2.2, `openspec/changes/store-onboarding-kyc/`. Cakupan yang sudah ada: backend. Web, Flutter, dan E2E belum (lihat bagian 4).

## 1. Endpoint

| Route | Peran | Catatan |
|---|---|---|
| `PUT/GET /seller/store/onboarding/draft` | SELLER | draft per langkah (1-4); `ktp_nik` dan `password` ditolak di draft |
| `POST /seller/store/onboarding` | SELLER | hasil `201` toko `PENDING_REVIEW`; draft dihapus |
| `PUT /seller/store/radius` | SELLER | batas `radius_global_min_m`/`max_m` dari `system_settings` |
| `PUT /seller/store/open` | SELLER | `open`, `closed_until` (hanya saat tutup) |
| `PUT /seller/store/hours` | SELLER | mengganti seluruh jam; tanpa tumpang tindih; atomik |
| `PUT /seller/store/delivery-fee` | SELLER | `FREE`/`FLAT`/`TIERED`, `min_order_amount`, `est_prep_minutes` 1-240 [DERIVED] |
| `POST /seller/heartbeat` | SELLER | Redis dulu, DB maksimal tiap 5 menit |
| `GET /admin/stores/{id}` | semua admin | KTP hanya 4 digit terakhir |
| `POST /admin/stores/{id}/approve｜reject｜suspend｜activate` | OPS_ADMIN, SUPER_ADMIN (`ManageStores`) | reject/suspend wajib `reason`; audit + outbox WA dalam satu transaksi |

Token pembeli atau aplikasi lain di rute penjual: `403 FORBIDDEN_ROLE` "Anda tidak memiliki akses." (dicek sebelum body). Penjual hanya menyentuh toko miliknya (`owner_id`); tanpa toko: 404.

## 2. KYC

- NIK: 16 digit, kode provinsi dikenal [VERIFY A5], tanggal 01-31 (perempuan +40), bulan 01-12 (`domain/src/store_rules.rs`).
- Disimpan: `ktp_hash = sha256(pepper‖nik)` (unik: satu KTP satu toko, `409 ALREADY_EXISTS` "KTP sudah terdaftar pada toko lain."), `ktp_last4`, `ktp_enc` (AES-GCM, `Keyring`, AAD `stores.ktp_enc`). NIK polos tidak pernah disimpan maupun dikembalikan.
- Dokumen wajib: KTP, selfie KTP, foto toko; milik pemanggil, `purpose` sesuai, dan `verified_at` terisi. Kurang: `400` "Lengkapi semua dokumen KYC.".
- Titik toko di luar semua `service_areas` aktif: `422 OUT_OF_SERVICE_AREA` (bila tidak ada poligon aktif, area bebas).

## 3. Migrasi dan kode galat

`0019_store_onboarding.sql`: `store_onboarding_drafts`, `stores.consecutive_missed_orders`. Kode baru `OUT_OF_SERVICE_AREA` (422) [DERIVED].

## 4. Belum dikerjakan

Cooldown dan persetujuan perubahan lokasi (3.4, 4.4), staf notifikasi + OTP (3.5), auto-tutup dan badge offline (3.2, 3.6 sisi worker), URL bertanda tangan dokumen KYC untuk admin (4.3), daftar admin toko, web wizard dan halaman admin, Flutter, fixture/Playwright/Maestro, deploy, DoD.

## Lanjutan (2026-12-05)

- `PUT /seller/store/location` (SEL-STO-04): titik baru masuk `pending_location`, lokasi aktif tetap dipakai discovery. Titik harus di area layanan (422 `OUT_OF_SERVICE_AREA`). Jeda `store_location_change_cooldown_days` (30, [DERIVED], migrasi 0020) dihitung dari `max(location_changed_at, location_requested_at)`; pelanggaran 409 `LOCATION_CHANGE_COOLDOWN`. Pemeriksaan dan penyimpanan satu `UPDATE` (tanpa balapan). Body berupa fix GPS lengkap (`lat,lng,accuracy_m,captured_at,is_mock,provider`) dan header `X-Integrity-Token`; dinilai `SellerGpsGuard` (mock 403 `MOCK_LOCATION_DETECTED`, loncat kecepatan, integritas). `POST /seller/store/onboarding` menilai field `location` dengan cara yang sama (`run_check_hashed`, hash seluruh body).
- `POST /admin/stores/{id}/location/approve|reject` (`ManageStores`): setujui menyalin ke `location` dan mengisi `location_changed_at`; tolak wajib beralasan dan mengembalikan jatah cooldown. Keduanya menulis `admin_audit_logs` dalam transaksi dan menghapus cache kartu toko.
- `GET /admin/stores/{id}/documents/{doc_type}/url` (`ManageStores`): URL baca <= 60 detik untuk dokumen KYC; setiap akses menulis audit `STORE_KYC_VIEW` (gagal audit = tanpa URL). 503 bila storage belum dikonfigurasi.
- `GET /seller/store`: status toko untuk penjual (`open_effective` dari saklar manual + `closed_until` + jam operasional zona toko, `offline` bila `last_seen_at` lebih tua dari `seller_offline_after_min`, `location_pending`). Logika murni di `domain::store_hours` (offset tetap WIB/WITA/WIT, tanpa DST).
- Staf notifikasi (SEL-STO-05, migrasi 0021 `store_notify_phones`): `POST /seller/store/staff/otp` (OTP `ADD_STAFF_PHONE`), `POST /seller/store/staff` (verifikasi OTP, maks 2 dengan kunci baris toko), `GET` dan `DELETE /seller/store/staff/{id}` (filter `store_id`; milik toko lain = 404). Penerima WA ikut daftar ini belum dihubungkan ke pengirim notifikasi.
- `GET /admin/stores?status=` (daftar maks 100, tanpa KTP) dan halaman web `/admin/stores` dan `/admin/stores/[id]` (peran hanya-lihat tanpa tombol keputusan; dokumen dibuka lewat URL 60 detik saat diklik).
- Aplikasi penjual (Flutter): rute `/onboarding` (wizard) dan `/store` (status toko; tanpa toko diarahkan ke wizard). Draft hanya menyimpan nama, deskripsi, alamat, koordinat, radius; NIK dan berkas tetap di perangkat sampai dikirim. Pemanggilan API memakai `extra: {auth: true}` agar Bearer terpasang.
- Tutup otomatis (E03): handler `AUTO_CANCEL_SELLER_TIMEOUT` menambah `consecutive_missed_orders`; mencapai `auto_close_after_missed_orders` (2) mematikan saklar buka, mengisi `auto_closed_at`, dan menolkan penghitung (migrasi 0022). `GET /seller/store` memberi `auto_closed` sebagai peringatan di web dan aplikasi sampai penjual membuka toko lagi. Pembatalan karena kegagalan platform tidak dihitung.
- Staf notifikasi ikut menerima WA pesanan baru dan pengingat (paket `to_seller`); parameter sama dengan penjual, tanpa data pembeli.
- Aplikasi penjual: halaman Toko saya punya buka/tutup, radius, ajukan lokasi; `HeartbeatHost` di beranda mengirim heartbeat tiap 60 detik.

## Lanjutan (2026-12-06)

- Kirim ulang (E06): `POST /seller/store/onboarding` dari penjual yang tokonya `REJECTED` memakai ulang baris toko (nama, alamat, titik, radius, NIK diganti; dokumen KYC lama diganti; status `PENDING_REVIEW`; `status_reason` dikosongkan). Alasan penolakan lama tetap di `admin_audit_logs` (`STORE_REJECT`). Status lain tetap 409 `ALREADY_EXISTS`. Web: tombol "Perbaiki dan kirim ulang" di `/seller/store` menuju wizard; Flutter: `store_resubmit_button`.
- Audience web (A43): `GpsService::check` melewati Play Integrity untuk `SellerWeb`/`AdminWeb` (level dicatat `WEB`); validasi fix, mock, dan loncat kecepatan tetap berlaku.
- Halaman toko web punya form ongkir (`PUT /seller/store/delivery-fee`: gratis, tetap, bertingkat); nilai tersimpan belum dimuat ulang ke form.
- Web mengunggah KYC langsung ke bucket (presigned POST), jadi bucket butuh CORS untuk origin web; dev: `infra/s3-cors.json` lewat `s3-init`.
- E2E: `global.spec.ts` (N04, M04) berjalan serial di project `api-global`; `chromium` menunggu project itu. Hook `POST /__test__/clock/advance` kini menerima detik negatif (M04: tanda tangan URL tampak 120 dtk lalu). `composeRedis('start')` menunggu Redis selesai memuat (BusyLoading) supaya tes sesudah tes "Redis mati" tidak gagal.
