## Gate 0 decisions

### Actors and role matrix
Change ini tidak memberi izin role pengguna; hanya menetapkan penegak. Matriks rinci ada di `auth-rbac-isolation`.

| Role | Action | Grant/Refuse |
|---|---|---|
| Anonim | `/public/*`, `/healthz`, `/readyz`, `/openapi.json` | Grant |
| Anonim | `/metrics` | Refuse `401 UNAUTHENTICATED` (hanya jaringan internal/Basic Auth) |
| Anonim | rute `/buyer/*`, `/seller/*`, `/admin/*` | Refuse `401 UNAUTHENTICATED` |
| Operator (shell) | `admin:create`, `jobs:run-once`, `settings:seed` | Grant (CLI, bukan HTTP) |
| Aplikasi (role DB) | DDL, UPDATE/DELETE tabel audit | Refuse |

### Data model
Seluruh DDL FRD §5.2 dipecah: `0001_extensions`, `0002_enums`, `0003_users_auth`, `0004_stores_catalog`, `0005_orders`, `0006_disputes_refunds`, `0007_antifraud`, `0008_notifications_jobs`, `0009_admin_settings_audit`, `9000_seed`. Perubahan terhadap FRD: `order_code_seq` dibuang (A13); `settings` tambahan `[DERIVED]`: `integrity_mode` (`STUB|REAL`, default `REAL`), `delivery_failed_contest_hours` 24, `cancel_during_delivery_min_seller_distance_m` 300, `seller_address_visible_days` 7, `seller_offline_after_min` 120 `[VERIFY]`, `auto_close_after_missed_orders` 2, `delivery_failed_min_wait_min` 15. Trigger `enforce_order_transition` memakai 22 pasangan FRD (sudah memuat T21).

### API / contract table
| Route | Operation | Permission | Notes |
|---|---|---|---|
| GET `/api/v1/public/config` | opsi radius, versi minimum, maintenance, ToS | anonim | tetap 200 saat maintenance |
| GET `/api/v1/public/stats` | jumlah toko/order | anonim | cache 10 mnt; 503 bila gagal |
| GET `/api/v1/public/categories` | pohon kategori aktif | anonim | cache `cat:tree` 10 mnt |
| GET `/healthz` · `/readyz` | liveness · DB+migrasi | anonim | |
| GET `/metrics` | Prometheus | internal/Basic Auth | |
| GET `/openapi.json` | kontrak | anonim | identik dengan `openapi/openapi.json` |

### Errors
| Status | Code | Message | Rule |
|---|---|---|---|
| 400 | `VALIDATION_ERROR` | Input tidak valid. | field tak dikenal, rentang, `limit>50`, body >1 MB |
| 401 | `UNAUTHENTICATED` | Autentikasi diperlukan. | tanpa token / metrics tanpa Basic Auth |
| 404 | `NOT_FOUND` | Data tidak ditemukan. | rute tak ada, objek orang lain |
| 409 | `ALREADY_EXISTS` | Data sudah ada. | CLI admin duplikat |
| 422 | `IDEMPOTENCY_KEY_REUSED` | Kunci idempotensi sudah dipakai untuk permintaan lain. | payload beda |
| 426 | `APP_UPGRADE_REQUIRED` | Versi aplikasi terlalu lama. Silakan perbarui. | `X-App-Version < min_app_version.<app>` |
| 429 | `RATE_LIMITED` | Terlalu banyak permintaan. Coba lagi nanti. | `Retry-After`; juga fail-closed OTP/PIN/login saat Redis mati [ASSUMPTION] |
| 503 | `MAINTENANCE` | Sistem sedang dalam pemeliharaan. | `maintenance_mode=true` |

### Events
`ch:settings` (invalidasi `cfg:{key}`), job `PURGE_EXPIRED_OTP`, `PURGE_EXPIRED_TOKENS`, `PURGE_ORPHAN_MEDIA`, `ARCHIVE_LOGS`.

### Test data per scenario step
- Database baru per run (`sqlx::test` / Docker), seed `9000_seed`.
- 5.000 toko sintetis untuk C14/E03 (skrip `infra/k6/seed_stores.sql`).
- Klien uji: `X-App-Id: com.daridanke.buyer`, `X-App-Version: 0.9.0` untuk N05.
- Origin asing `https://evil.example` untuk M07; body 2 MB untuk N08.

### Design system
- Design reference (ui-ux-pro-max): (gaya bersih v3: Minimalism & Swiss + Soft UI Evolution, kartu berbayangan tanpa garis, satu aksi oranye per layar) `design-system/daridanke/MASTER.md` + `tokens.css` + mockup `design-system/daridanke/mockups.html`: tidak ada layar khusus; ikuti token dan aturan umum. Implementasi harus sesuai; selisih dengan mockup adalah FAIL, bukan kosmetik. Token Tailwind/ThemeData diturunkan dari `tokens.css`.
- Styling approach: tidak ada UI pada change ini; token Tailwind dan ThemeData didefinisikan di change web dan mobile.

### Pages (web)
Tidak ada halaman (backend/infra saja).

### Browser journey
Tidak ada perjalanan browser. Perjalanan API (Playwright `request` fixture):
1. Operator menaikkan stack lokal, migrasi, seed; `/readyz` 200.
2. Klien anonim membaca `/public/config` dan melihat opsi radius 1/3/5/10 km.
3. Klien lama (`0.9.0`) ke rute buyer menerima 426 dengan pesan id-ID.
4. Klien mengirim 121 permintaan/menit dan menerima 429 dengan `Retry-After`.
5. Pengulangan checkout-style mutasi dengan `Idempotency-Key` sama menerima hasil sama.

### E2E scenarios
Runner: Playwright `request` fixture (project `api`) kecuali dinyatakan; skenario tanpa permukaan HTTP memakai `cargo test` (sqlx::test) atau k6.

| Id | Type | Platform | Role | Page / screen | Steps | Expected | API/DB state | Data |
|---|---|---|---|---|---|---|---|---|
| platform-foundation-C01 | common | api | operator | `/readyz` | migrate dari DB kosong | `migrations: head` | semua tabel ada | DB baru |
| platform-foundation-C02 | common | api | sistem | trigger | 22 pasangan sah | berhasil, version+1 | version naik | order uji |
| platform-foundation-C03 | common | api | sistem | seed | jalankan seed | key §4.0 lengkap | 7 kategori | DB baru |
| platform-foundation-C04 | common | api | sistem | settings | ubah dalam rentang | tersimpan + riwayat | cache terhapus | key uji |
| platform-foundation-C05 | common | api | anonim | `/public/config` | GET | envelope sukses | request_id sama | — |
| platform-foundation-C06 | common | api | anonim | `/openapi.json` | regen + diff | tidak ada selisih | berkas = respons | — |
| platform-foundation-C07 | common | api | anonim | `/public/config` | GET | opsi radius 4 nilai | — | seed |
| platform-foundation-C08 | common | api | anonim | `/healthz`,`/readyz` | GET | 200 | — | — |
| platform-foundation-C09 | common | api | admin sistem | cache | ubah setting, baca config | nilai baru ≤1 dtk | cfg dihapus | key uji |
| platform-foundation-C10 | common | api | pengguna uji | mutasi idempoten | kirim 2× key sama | hasil sama, replay | 1 efek | key UUID |
| platform-foundation-C11 | common | api | anonim | semua rute | GET | header keamanan ada | — | — |
| platform-foundation-C12 | common | api | sistem | worker | 2 worker, 1 job | diproses sekali | DONE | job uji |
| platform-foundation-C13 | common | api | sistem | housekeeping | purge OTP/token | kedaluwarsa terhapus | aktif tetap | Clock maju |
| platform-foundation-C14 | common | api | k6 | discovery | 5.000 toko | p95 ≤ 300 ms | — | seed toko |
| platform-foundation-C15 | common | api | operator | compose | up + migrate + run | `/readyz` 200 | bucket privat | .env.example |
| platform-foundation-N01 | negative | api | sistem | trigger | COMPLETED→PENDING_SELLER | `INVALID_STATE_TRANSITION` | tidak berubah | order uji |
| platform-foundation-N02 | negative | api | operator | CLI | admin:create dua kali | `ALREADY_EXISTS` | 1 admin | email uji |
| platform-foundation-N03 | negative | api | sistem | settings | radius max 30000 | `VALIDATION_ERROR` | tidak berubah | key uji |
| platform-foundation-N04 | negative | api | anonim | rute tak ada | GET | `NOT_FOUND` envelope | — | — |
| platform-foundation-N05 | negative | api | klien lama | `/buyer/*` | versi 0.9.0 | `APP_UPGRADE_REQUIRED` | tidak berubah | min 1.0.0 |
| platform-foundation-N06 | negative | api | pengguna | default limit | 121 req/mnt | `RATE_LIMITED` | — | akun uji |
| platform-foundation-N07 | negative | api | pengguna | idempotensi | key sama payload beda | `IDEMPOTENCY_KEY_REUSED` | tidak berubah | key UUID |
| platform-foundation-N08 | negative | api | anonim | body besar | 2 MB JSON | `VALIDATION_ERROR` BODY_TOO_LARGE | — | — |
| platform-foundation-N09 | negative | api | sistem | worker | gagal 8× | FAILED | last_error | job gagal |
| platform-foundation-N10 | negative | api | operator | config | tanpa DATABASE_URL | berhenti, nama variabel | — | env kosong |
| platform-foundation-E01 | edge | api | sistem | migrasi | jalankan ulang | tidak ada perubahan | skema sama | — |
| platform-foundation-E02 | edge | api | sistem | discovery | di luar salah satu radius | tidak muncul | — | toko 3000/4000 m |
| platform-foundation-E03 | edge | api | sistem | discovery | EXPLAIN 5.000 toko | pakai GiST | — | seed toko |
| platform-foundation-E04 | edge | api | anonim | paginasi | limit=500 | `VALIDATION_ERROR` MAX_50 | — | — |
| platform-foundation-E05 | edge | api | anonim | maintenance | mode on | 503 + healthz 200 | — | setting uji |
| platform-foundation-E06 | edge | api | anonim | `/public/stats` | query gagal | 503, config 200 | — | fault inject |
| platform-foundation-E07 | edge | api | pengguna | Redis mati | OTP vs discovery | OTP fail-closed, discovery jalan | — | stop redis |
| platform-foundation-E08 | edge | api | pengguna | idempotensi | 2 paralel | 1 efek | 1 baris | key UUID |
| platform-foundation-E09 | edge | api | sistem | jobs | dedupe_key sama | 1 baris | — | key uji |
| platform-foundation-E10 | edge | api | sistem | housekeeping | bukti 23 bulan | tidak dihapus | tetap | Clock maju |
| platform-foundation-M01 | mischief | api | role app | audit | UPDATE/DELETE | permission denied | tidak berubah | — |
| platform-foundation-M02 | mischief | api | role app | DDL | DROP TABLE | ditolak | tabel ada | — |
| platform-foundation-M03 | mischief | api | anonim | `/metrics` | GET tanpa auth | `UNAUTHENTICATED` | — | — |
| platform-foundation-M04 | mischief | api | sistem | Redis | scan kunci | semua TTL, tanpa PII | — | alur cache |
| platform-foundation-M05 | mischief | api | anonim | validasi | field `is_admin` | `VALIDATION_ERROR` UNKNOWN_FIELD | tidak berubah | — |
| platform-foundation-M06 | mischief | api | developer | CI | SQL concat | lint gagal | — | berkas uji |
| platform-foundation-M07 | mischief | api | anonim | CORS | origin evil | tanpa ACAO | — | — |
| platform-foundation-M08 | mischief | api | anonim | `/buyer/cart` | tanpa token | `UNAUTHENTICATED` | — | — |
| platform-foundation-M09 | mischief | api | developer | CI | DTO berubah tanpa regen | CI gagal | — | PR uji |
| platform-foundation-M10 | mischief | api | anonim | `/admin:create` | HTTP | `NOT_FOUND` | tanpa akun | — |

Rencana berkas: `e2e/tests/platform-foundation/<id>.spec.ts` untuk skenario Playwright; skenario `cargo-test` ada di `backend/tests/foundation_*.rs`; k6 di `infra/k6/discovery.js`.

### Open questions
None. (A10 `seller_offline_after_min` bernilai default 120 [VERIFY] dengan pemilik bisnis sebelum change `store-onboarding-kyc` apply; tidak menghalangi change ini.)
