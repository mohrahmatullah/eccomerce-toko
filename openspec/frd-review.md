# FRD review

Source: `FRD.md` v1.0 (2026-12-02). Reviewed in full. Status: R = resolved by the user, A = `[ASSUMPTION]` recorded, V = `[VERIFY]` before apply.

| # | FRD id | Quote | Question | Decision | Status |
|---|---|---|---|---|---|
| R1 | §3.3 T14 vs §2.2 | T14 actor "BUYER/SELLER"; matrix: SELLER "Ajukan komplain ✖" | May the seller trigger `OUT_FOR_DELIVERY → DISPUTED`? | Buyer only. Seller uses T12 (delivery-failed) or T8 (cancel). T14 actor = BUYER. | R (2026-12-02) |
| R2 | §3.2 `DELIVERY_FAILED` final, §5.2 trigger `('DELIVERY_FAILED','DISPUTED')`, T12 "pembeli bisa menyanggah dalam 24 jam" | Final status that can still move to DISPUTED, and the move has no T number | Resolve contradiction | Add **T21** `DELIVERY_FAILED → DISPUTED` (BUYER, within 24 h of `cancelled_at`/failure time). `DELIVERY_FAILED` is non-final for 24 h; job `FINALIZE_DELIVERY_FAILED` closes the window. New setting `delivery_failed_contest_hours`=24 `[DERIVED]`. T19 stays (`DISPUTED → DELIVERY_FAILED`). | R (2026-12-02) |
| A1 | Mobile E2E | FRD names `integration_test` (Flutter) only | Which tool drives the APKs end to end? | Maestro (user choice). Flutter `integration_test` stays a unit-level extra, not acceptance. | R |
| A2 | SEC-12 / BUY-GPS-02 | Play Integrity + `mock_gps_policy=BLOCK` | Emulator cannot pass Play Integrity or be a real device; Maestro sets location through the emulator | `dev`/`test` backend runs `integrity_mode=STUB` (accepts a fixed test token) and the app flavor `dev` skips Play Integrity; mock GPS from emulator geo-fix is allowed only under `mock_gps_policy=WARN` in test. Prod always `BLOCK` + real attestation. Marked `[DERIVED]` setting `integrity_mode`. | A |
| A3 | §4.1 BUY-AUTH-01 | "OTP + PIN 6 digit aplikasi atau password" | Which credential? | Password (8–72 chars) + OTP for registration/new device. No app PIN in v1. | A |
| A4 | §3.3 T13 | "penjual belum tiba (jarak > 300 m)" | Number not in §4.0 settings | New setting `cancel_during_delivery_min_seller_distance_m`=300 `[DERIVED]`. | A |
| A5 | SEL-AUTH-01 VAL | "KTP 16 digit (checksum wilayah dasar)" | What is the checksum? Not defined | v1 validates 16 digits and plausible province code (first 2 digits in a configured list `[VERIFY]` source: Dukcapil province codes); no external NIK verification. | A |
| A6 | SEL-PRD-01 EC | "produk terlarang (rokok? miras? obat keras)" | List not defined | Admin-managed `prohibited_keywords` setting and `categories.is_prohibited`; seed list is empty; owner supplies list before go-live `[VERIFY]`. | A / V |
| A7 | BUY-AUTH-01 EC | "SMS fallback" / `sms.rs` | Provider unnamed | Interface only (`SmsProvider` trait), disabled by default; provider chosen at go-live `[VERIFY]`. | A / V |
| A8 | SEC-12 | "daftar sertifikat resmi" | SHA-256 certs of the two release keystores | Supplied by owner via env `PLAY_INTEGRITY_CERT_SHA256_BUYER/SELLER` `[VERIFY]`. | V |
| A9 | SEC-27 | "alamat dihapus dari tampilan penjual setelah order final + 7 hari" | Setting? | `seller_address_visible_days`=7 `[DERIVED]`. | A |
| A10 | §3.8 | "toko yang tidak membuka app >X jam" | X not defined | Setting `seller_offline_after_min`=120 `[DERIVED]` `[VERIFY]`. | A |
| A11 | SEL-STO-02 | "Auto-tutup saat 2 pesanan berturut-turut missed" | Constant not in §4.0 | Setting `auto_close_after_missed_orders`=2 `[DERIVED]`. | A |
| A12 | §3.7 / T12 | "≥ `delivery_failed_min_wait_min` (15 mnt)" | Key missing in §4.0 table | Add `delivery_failed_min_wait_min`=15 to settings seed `[DERIVED]`. | A |
| A13 | §5.2 | `CREATE SEQUENCE order_code_seq` unused; `order_code` "acak" | Which wins? | Random suffix per FRD; sequence dropped from the migration `[DERIVED]`. | A |
| A14 | §5.2 `order_handovers` | `pin_encrypted` stored so PIN can be shown again; T10 says "hash di DB" | Both? | Both: hash for verify, AES-GCM ciphertext for re-display to buyer only (SEC-37). | A |
| A15 | §6.7 `force-cancel` | Strike effect not stated | Does admin force-cancel create a strike? | No automatic strike; the admin may add one explicitly with reason `[ASSUMPTION]`. | A |
| A16 | §7.5 NFR "p95 ≤ 300 ms" | Needs a load fixture | Measured how? | k6 script with 5 000 stores seed; budget checked in `platform-foundation`/`hardening-release`, not in per-change E2E. | A |
| A17 | §6.3 | `aud` for web seller is `daridanke-seller-web`, distinguished by `X-App-Id` | Pair rule | `web-seller` → `daridanke-seller-web`; `com.daridanke.seller` → `daridanke-seller`; any other pair → 401 `AUDIENCE_MISMATCH`. | A |
| A18 | §4.1 BUY-DSP-02 | "banding sekali ke admin senior (opsional v1.1)" | In v1? | Deferred to v1.1. | A |
| A19 | §4.2 SEL-PRD-03, §7.8 | CSV import, order-reply reviews, store report | In v1? | Deferred (FRD marks v1.1). Listed in traceability as `deferred`. | A |
| A20 | Language | Prompt mixed EN/ID | Spec language | Indonesian prose, English keywords/codes. | A |

No blocking question remains. `[VERIFY]` items must be closed before `apply` of the change named in `openspec/frd-traceability.md`.

## Added during generation (from fork reports, 2026-12-02)
| # | FRD id | Item | Decision | Status |
|---|---|---|---|---|
| A21 | §7.6, §7.5, §7.7, §7.9, §8.5 | No ids in the FRD | Derived ids PRV-01..04, NFR-01..11, GOLIVE-01, RUNBOOK-01, DOD-01..08, ORDER-85 (see traceability) | A |
| A22 | §7.6 vs `gps_integrity_events.point` | Table stores points; §7.6 limits location to orders/addresses | Point stored only for anomaly events; tested in `buyer-profile-reviews-privacy-E08` | A |
| A23 | G9 "rating dua arah" | No endpoint or criteria for seller→buyer rating | Deferred (non-goal of `fraud-reputation`) | A |
| A24 | T8 `BUYER_UNREACHABLE` | "terbukti (chat/log)" has no evidence mechanism | Evidence = order chat + recorded contact attempts; confirm with owner | V |
| A25 | §4.0 `cod_max_amount_*` | No limit for tier `REGULAR` | `cod_max_amount_regular` `[VERIFY]` owner value; until then = `NEW` limit | V |
| A26 | SEC-38 | IP allowlist for Meta | Optional; HMAC + replay + idempotency in `notifications-worker` | A |
| A27 | §7.5 uptime 99,5% | Not provable in CI | NEEDS-HUMAN (NFR-02) | A |
Other `[DERIVED]` settings/codes/tables are listed per change in `frd-traceability.md` › Derived.
| A28 | Design | Logo, token tiga lapis, mockup layar dan komponen tabel admin (`design-system/daridanke/`) | Disetujui pemilik 2026-12-02; menjadi design reference semua change UI | R |

## Added during `platform-foundation` apply (2026-12-03)
| # | FRD id | Item | Decision | Status |
|---|---|---|---|---|
| A29 | §6.1 | FRD tidak punya kode untuk 500 dan untuk 503 selain pemeliharaan | `INTERNAL_ERROR` (500) dan `SERVICE_UNAVAILABLE` (503: statistik gagal, `/readyz` gagal, timeout, klaim idempotensi menggantung) `[DERIVED]` | A |
| A30 | §6.4 | `/public/config` memuat "URL ToS" tanpa sumber | Env `TOS_URL` (bawaan `https://daridanke.id/syarat-ketentuan`) `[DERIVED]`; pemilik mengganti URL sebenarnya | V |
| A31 | G15 / SEC-35 | Idempotensi "Redis SET NX sebagai jalur cepat" | Hanya tabel `idempotency_keys` (klaim atomik `ON CONFLICT`) sebagai pemutus; jalur cepat Redis belum dipasang karena tidak mengubah hasil dan menambah mode gagal. Tambahkan bila profil beban meminta `[DERIVED]` | A |
| A32 | §6.2 vs advisori RUSTSEC-2026-0543 | FRD menetapkan `DateTime<Utc>` (chrono); chrono ditandai *unmaintained* (informasional, tanpa celah) | Tetap chrono; diabaikan di `deny.toml` dengan alasan. Alternatif: pindah ke crate `time`. Keputusan pemilik (R3) | V |
| A33 | §7.7 | Operator butuh mengubah setting sebelum Admin Console ada | CLI `api settings:set --key --value --by` `[DERIVED]`, memakai validasi + riwayat + invalidasi cache yang sama | A |
| A34 | SYS-05 | "arsip log > 12 bulan" tanpa tujuan arsip | `ARCHIVE_LOGS` menghapus `gps_integrity_events` > 12 bulan (belum ada penyimpanan arsip v1); retensi bukti sengketa 24 bulan tidak disentuh | V |
| A35 | §8 | Image MinIO tidak dapat ditarik (2026-12-03) | Dev memakai RustFS (S3 API); produksi bebas (R2/S3). CLAUDE.md masih menyebut MinIO | A |
| A36 | §7.5 | Discovery sebenarnya milik `discovery-radius` | Anggaran k6 diukur lewat rute uji `/api/v1/_test/discover` yang memanggil query produksi; ulangi pada rute asli di change itu | A |

## Added during `auth-rbac-isolation` apply (2026-12-04)
| # | FRD | Gap | Keputusan | Status |
|---|---|---|---|---|
| A37 | SEC-03, §6.10 | "5 gagal/15 mnt per IP dan akun" untuk login admin; `RateLimiter` tidak punya baca-tanpa-hitung | Kunci per AKUN lewat `users.failed_login_count/locked_until`; per-IP belum. Perlu operasi `peek` di `cache::rate_limit` | OPEN [VERIFY] |
| A38 | SEC-02 | Revokasi access token saat logout/reset/reuse tanpa menambah klaim JWT | Epoch per perangkat `devices.session_valid_after` + cek refresh token hidup di `authenticate`; `iat` token baru = max(now, epoch) | A |
| A39 | SEC-05 | Angka lockout login (5, 15 mnt, x2, 24 jam), batas 3 akun/perangkat, jendela re-auth, umur sesi admin | `system_settings` [DERIVED]: `login_*`, `device_max_buyer_accounts`, `admin_*` (migrasi 0010, 0012, 0013) | A |
| A40 | SEC-20 | Guard `PHONE_NOT_VERIFIED` belum punya endpoint order | Extractor `VerifiedPhone` + rute uji `/_test/guard/order`; dipasang pada order oleh change `checkout` | A |
| A41 | BUY-AUTH-03 | PII snapshot di `orders` setelah hapus akun | Tidak diubah (data transaksi tetap); keputusan retensi PII order milik change `orders` | OPEN [VERIFY] |
| A42 | §6.7 | Rute admin pertama `PUT /admin/settings/{key}` dibuat di sini agar M05 teruji | `admin-console` memperluas dan memakai `AuthAdmin` | A |
| A43 | SEC-12/15 | Web penjual (`SellerWeb`) tidak bisa menghasilkan token Play Integrity, tetapi `GpsGuard` menerapkan cek integritas pada audience itu | Klien web mengirim fix tanpa sinyal mock; kebijakan cek integritas untuk web (lewati atau tolak) milik change `gps-integrity` | RESOLVED 2026-12-06: pengguna mengizinkan audience web (`SellerWeb`/`AdminWeb`) melewati cek Play Integrity di `GpsService::check`; mock dan loncat kecepatan tetap berlaku, level integritas dicatat `WEB` |

## Added during `disputes-refunds` apply (2026-12-06)
| # | FRD | Gap | Keputusan | Status |
|---|---|---|---|---|
| A44 | §3.4 T21 | Sanggahan pembeli atas DELIVERY_FAILED hanya punya satu keputusan mediator (`DELIVERY_FAILED_UPHELD`); tidak ada jalur "sanggahan diterima" | Sanggahan diterima belum dimodelkan; penjual hanya bisa CONTEST. Perlu keputusan owner (mis. refund otomatis atau pembatalan strike) | OPEN [VERIFY] |
| A45 | SEC-03 | Keputusan mediator butuh re-auth | `require_reauth` hanya pada `/disputes/{id}/decision` | A |
| A46 | §3.4 | Satu sanggahan T21 per pesanan | Sanggahan kedua = `422 COMPLAINT_WINDOW_CLOSED` | A |
| A47 | §3.6 | `mark-defaulted` | Syarat: laporan pembeli `received=false` dan `now >= due_at`; blacklist progresif milik `fraud-reputation` | A |
| A48 | §3.4 | Endpoint turunan | `/seller/disputes/{id}/return-picked-up`, `/buyer/disputes/{id}/return/confirm`, `/seller/disputes/{id}/messages`, URL bukti 3 peran, `dispute_buyer_message_limit` | A [DERIVED] |

## Added during `fraud-reputation` apply (2026-12-06)
| # | FRD | Gap | Keputusan | Status |
|---|---|---|---|---|
| A56 | SEC-24 | Pola "jarak pesanan mencurigakan" tanpa ambang di FRD | Belum diimplementasi; butuh ambang owner (`pattern_distance_suspicious_m`) | OPEN [VERIFY] |
| A57 | SEC-22 | Banding akun `SUSPENDED`/`BLACKLISTED` tidak bisa lewat app (sesi mati) | `/me/appeals` untuk akun bersesi; banding akun suspend lewat dukungan/kanal luar app | OPEN [VERIFY] |
| A58 | SEC-24 | Ambang pola (5 batal/perangkat/24 jam, 3 akun/perangkat, 3 batal ke toko sama) | `system_settings` [VERIFY] default di migrasi 0028 | OPEN [VERIFY] |
| A59 | SEC-27 | Teks keselamatan fisik | "Bertemu penjual di tempat ramai bila memungkinkan" [VERIFY] | OPEN [VERIFY] |
| A60 | SYS-04 | Rating TRUSTED belum ada sumbernya | Rating kosong tidak menghalangi; < 4,5 menahan di REGULAR | A [ASSUMPTION] |
| A61 | SEC-22 | IP tepercaya | Elemen terakhir `X-Forwarded-For` saat `TRUST_PROXY` | A |
| A62 | SEL-LAND-01 | CTA "Daftar" landing: belum ada pendaftaran akun penjual di web maupun app (hanya login) | Mengarah ke login/wizard toko; pendaftaran akun menunggu keputusan pemilik | OPEN [VERIFY] |
| A63 | SEL-LAND-02 | PWA butuh ikon PNG 192/512 untuk instalabilitas penuh | Sementara hanya SVG di `web/static/icons/` | OPEN [VERIFY] |
| A64 | SEL-NOTIF-01 | Nada notifikasi Flutter: pilihan tersimpan lokal, belum memilih kanal/nada FCM nyata | Pilihan UI + persistensi saja | OPEN [VERIFY] |
| A65 | SEL-LAND-03 | URL Play Store penjual (`PLAY_STORE_SELLER_URL`) belum ada | v1 distribusi APK langsung lewat GitHub Releases (repo publik, aset `daridanke-seller.apk`, URL `.../releases/latest/download/daridanke-seller.apk`) lewat `VITE_PLAY_STORE_SELLER_URL`; Play Store menyusul pasca-v1; kosong tetap fallback `#unduh-apk`. Keputusan pemilik 2026-12-12 | DECIDED |

## Added during `buyer-profile-reviews-privacy` apply (2026-12-11)
| # | FRD | Gap | Keputusan | Status |
|---|---|---|---|---|
| A66 | BUY-PRF | design menyebut `PUT /buyer/notification-settings` [DERIVED] | Memakai `PUT /buyer/notification-preferences {wa_notify}` yang sudah ada; FCM lewat `PUT /buyer/devices/fcm` | A |
| A67 | PRV-01 | Siapa yang kena gerbang persetujuan, dan pengguna lama tanpa `consent_log` | Hanya pembeli (extractor `AuthBuyer`); `/me/*`, `/public/*`, `/auth/*` dikecualikan; tanpa baris dianggap menyetujui versi dasar "1"; penjual belum digerbang | A [ASSUMPTION] |
| A68 | PRV-03 | `stores.closed_at` hanya kolom di design | Diisi job `ANONYMISE_USER` untuk toko milik penjual yang dihapus; retensi KYC dihitung dari kolom ini | A [DERIVED] |
| A69 | PRV-03 | Nomor telepon anonim | Konstanta `+620000000000` (bukan acak); unik hanya untuk akun tak terhapus | A |
| A70 | PRV-02 | Isi ekspor penjual | Hanya profil dan persetujuan; toko/produk penjual belum diekspor | OPEN [VERIFY] |
| A71 | BUY-RVW-01 | Menu navigasi admin untuk `/admin/reviews` | Belum ada nav admin (milik `admin-console`); halaman diakses lewat URL | RESOLVED: menu admin `web/src/lib/nav.ts` memuat `/admin/reviews` (SUPER, OPS) |
| A72 | §6.1 | Skema TS `schema.d.ts` tidak diregenerasi (`openapi-typescript` butuh unduhan) | Tipe ulasan admin ditulis tangan di `web/src/lib/api/admin.ts`. 2026-12-11: `schema.d.ts` diregenerasi (`npm run gen:api`, openapi-typescript 7.13 berjalan karena jaringan tersedia). Tipe respons tetap ditulis tangan karena anotasi `utoipa::path` handler konsol tidak memuat `body =` pada respons 200, jadi skema hanya memuat badan permintaan (lihat A86) | PARTIAL |
| A73 | PRV-04 | Guard minimisasi lokasi di `services/gps_risk.rs` | Tidak ditambah; hanya tes yang membuktikan discovery normal tidak menulis baris lokasi | A |
| A74 | BUY-PRF | Tema gelap | Palet gelap diturunkan dari token. 2026-12-11: diaudit; `onPrimary` putih di hijau `brand` 3.77:1, teks error 3.88:1, teks aksen 3.62:1, outline 1.6:1 gagal. Token `dark-*` ditambahkan di `tokens.json` (hijau-400 `#34D399`, merah-400 `#F87171`, oranye-300, permukaan netral-900/800, outline netral-500), `tokens.css` dan `app_tokens.dart` diregenerasi, `buildAppTheme` memakainya; `test/core/app_theme_contrast_test.dart` 13 tes (teks >= 4.5:1, outline >= 3:1). Web tidak punya tema gelap. Hanya tema buyer (seller tidak punya tema gelap) | CLOSED |
| A75 | PRV-04 | Kontak DPO | `dpo_contact` kosong di seed; layar Bantuan menampilkan "Kontak DPO belum tersedia." sampai pemilik mengisi | OPEN [VERIFY] |
| A76 | PRV-02/03 | Angka kebijakan (cooldown ekspor 24 jam, TTL berkas 24 jam, retensi bukti/KYC 24 bulan, audit 5 tahun) | `system_settings` [DERIVED]/[VERIFY] di migrasi 0030 | A [VERIFY] |
| A77 | ADM-AUTH-01 | Spesifikasi admin-console menyebut re-auth lewat `X-Reauth-Token`/TOTP (`REAUTH_REQUIRED`, `OTP_INVALID`) | Memakai mekanisme yang sudah dikirim auth-rbac-isolation: `POST /auth/admin/reauth {password}` membuka jendela `admin_reauth_window_sec`; tanpa jendela 401 `UNAUTHENTICATED` "Autentikasi ulang diperlukan."; password salah di modal 401. Skenario N03/N04 diuji dengan perilaku ini | A |
| A78 | ADM-AUTH-01 | Matriks menu design.md (13 menu; hitungan sebenarnya 14) | Toko, Pesanan, Sengketa, Log WA, Dasbor, Pembeli terlihat semua peran karena API change terdahulu mengizinkan baca SUPPORT_VIEWER; Ulasan, Template WA, Kategori, Pengumuman, Laporan = SUPER+OPS; Pengaturan, Akun admin, Audit = SUPER. Izin baru `ManageAnnouncements`, `ExportReports` (SUPER+OPS) | A [DERIVED] |
| A79 | ADM-FRD-01 | Halaman web flag fraud (`GET /admin/fraud-flags` sudah ada) | Dibuat 2026-12-11: `/admin/fraud-flags`, hanya baca, menu "Flag fraud" untuk semua sub-peran (API: `ViewOrders`), filter status/jenis, mockup di `mockups.html`, requirement di spec `admin-console-shell`, E2E admin-console-C11. Tidak ada tombol "tandai ditinjau": API-nya tidak ada (keputusan: tidak menambah endpoint di luar FRD) | CLOSED |
| A80 | ADM-AUD-01 | Isi kolom `ip` di audit | Diisi dari `ClientMeta` (nilai non-IP disimpan NULL) | A |
| A81 | ADM-ACC-01 | Arti "nonaktifkan admin" | `status='SUSPENDED'` + semua sesi dicabut; belum ada endpoint aktifkan ulang; peran terakhir SUPER_ADMIN aktif dilindungi (409 `LAST_SUPER_ADMIN`); ubah peran mencabut sesi target | A [DERIVED] |
| A82 | ADM-ANN-01 | Aturan pengumuman | `ends_at` harus > `starts_at` (CHECK DB + 400); judul 3-80, isi maks 300, tingkat INFO/WARNING, sasaran BUYER/SELLER/ALL; endpoint publik hanya yang aktif sekarang | A [DERIVED] |
| A83 | ADM-REP-01 | Format CSV laporan | Tanggal `DD/MM/YYYY HH:MM` WIB, Rupiah bilangan bulat tanpa pemisah, rentang bawaan 31 hari (maks 92), stores.csv tanpa batas bawaan, telepon/alamat pembeli tidak diekspor, sel berawalan `= + - @ TAB CR` diberi awalan `'` | A [DERIVED] |
| A84 | ADM-DASH-01 | Definisi KPI | "Hari ini" = hari WIB; tingkat batal dihitung 7 hari; GMV = total pesanan terkirim hari ini; respons penjual rata-rata 7 hari; WA gagal dan insiden GPS 24 jam | A [DERIVED] |
| A85 | ADM-USR-01 | Aturan status pembeli | Suspend hanya dari ACTIVE, aktifkan hanya dari SUSPENDED (selain itu 409 `INVALID_STATE_TRANSITION`); blokir perangkat menambah hash DEVICE (`services::auth::blacklist_hash`), mencabut sesi perangkat; blacklist dari UI memakai rute fraud-reputation (jenis PHONE); alasan wajib | A |
| A86 | ADM-CFG-01 | Tipe TS | `schema.d.ts` tidak diregenerasi; tipe konsol ditulis tangan di `web/src/lib/api/console.ts` (seperti A72). 2026-12-11: `schema.d.ts` diregenerasi; mengganti tipe tulisan tangan TIDAK praktis: handler konsol (`admin_dashboard`, `admin_buyers`, dst.) mengembalikan `serde_json::Value` dan `utoipa::path` tanpa `body =` pada respons 200, sehingga skema tidak memuat tipe respons. Prasyarat: DTO respons ber-`ToSchema` di backend (perubahan lintas banyak handler, di luar scope tahap ini) | PARTIAL |
| A87 | ADM-ACC-01 | Skenario E2E E02 (SUPER terakhir) | Tidak dapat dijalankan pada basis E2E bersama (banyak SUPER aktif dari tes lain); dicakup tes integrasi `admin_accounts_lifecycle_and_last_super_guard` | A |
| A88 | SEC-02, SEC-04 (hardening-release C04, N03, M05) | Kode galat lintas-peran | Spesifikasi menulis `403 AUDIENCE_MISMATCH` untuk token silang. Perilaku terkirim: pembeli di `/seller/*` dan penjual di `/buyer/*` mendapat `403 FORBIDDEN_ROLE` atau `AUDIENCE_MISMATCH` (tergantung lapisan penolak); token Bearer di `/admin/*` mendapat `401 UNAUTHENTICATED` (rute admin hanya mengenal cookie sesi). Semuanya penolakan tanpa efek; tes (`hardening-release/api.spec.ts`) menerima himpunan kode ini dan menegaskan tidak pernah 2xx/404/5xx | A |
| A89 | SEC-04 (hardening-release M01) | Cookie admin di `/buyer/*` | Spesifikasi: `403 AUDIENCE_MISMATCH`. Terkirim: `401 UNAUTHENTICATED` (cookie admin bukan kredensial pembeli/penjual) | A |
| A90 | SEC-04 (hardening-release M03) | `X-App-Id` tidak cocok dengan token | Spesifikasi: `AUDIENCE_MISMATCH`. Terkirim: `401 UNAUTHENTICATED` (L2 diperiksa sebelum audience). Tanpa efek | A |
| A91 | RUNBOOK-01 (C15) | Pesan `TOKEN_EXPIRED` | Spesifikasi: "Sesi berakhir. Masuk kembali." Terkirim: "Sesi telah berakhir. Silakan masuk kembali." (kode dan status sama). Tes menegaskan kode | A |
| A92 | NFR-08 | Format Rupiah/tanggal di kode lama | Helper kanonik `Rp 12.500` dan `02 Des 2026, 17.00 WIB` ada di Rust (`domain::format`), TS (`web/src/lib/utils/format.ts`), dan Dart (`id_format.dart`) dengan uji C10. Pemanggil lama belum dimigrasi (WA `Rp30.000`, web `rupiah`, Dart discovery `formatRupiah`) agar tidak mengubah teks yang sudah diuji change lain | OPEN |
| A93 | NFR-10 | `integration_test` Flutter | Spesifikasi menyebut jenis ini; proyek memakai Maestro untuk E2E mobile (CLAUDE.md) dan tes widget `test/`. Inventaris (`check-test-inventory.sh`) memenuhi jenis itu dengan keduanya | A |
| A94 | NFR-11 | `backend/Dockerfile` | `backend/Dockerfile` + `.dockerignore` ada: multi-stage (rust:1-bookworm -> debian:bookworm-slim), uid 10001 non-root, tanpa secret (semua dari env), HEALTHCHECK `/healthz` (port 8080; ubah bila `BIND_ADDR` diganti; nonaktifkan untuk `--mode worker`). Migrasi dijalankan terpisah. Verified 2026-12-12 on 6675042: `docker build` ok, `id`=10001, container `--mode all` healthy. Job CI `docker-image` (tanpa push). Push image/deploy tetap milik pemilik | A |
| A95 | NFR-02 (E07), NFR-03 (E05) | Kedalaman uji | E05 kini menjalankan 2 API + 2 worker proses nyata (300 job, attempts=1) dan E07 membangun biner dari 2 migrasi sebelumnya lalu menjalankannya pada skema terbaru (register+login); guard statis tetap. Verifikasi pada staging nyata tetap NEEDS-HUMAN | A |
| A96 | NFR-01 (E06) | Pengukuran k6 | E06 dijalankan ulang 2026-12-12 dengan `RUN_K6=1` (k6 via Docker; p95 discovery 7,6 ms; `run.sh` diperbaiki agar API start). Checkout kini ikut E06 (`run-checkout.sh`, p95 order 84 ms, DB 1 toko). mitmproxy belum dipasang. Seed ada di `infra/k6/seed_stores.sql` (spesifikasi: `infra/seed/stores_5000.sql`) | A |
| A97 | RUNBOOK-01 | `auth_min_iat` | Setting baru (seed migrasi 0032, default 0) dapat diubah dari UI pengaturan; `sessions:revoke-all` mengisinya dengan waktu pencabutan dan operator tidak wajib (`--by` opsional). Hanya mencabut token terbit sebelum nilai itu | A [DERIVED] |
| A98 | SEC-40 | Pinning dan `network_security_config.xml` | Pin SPKI dari `--dart-define=SPKI_PINS` (minimal 2 pin); build rilis dengan base URL https tanpa pin gagal saat start (fail-closed). `network_security_config.xml` tidak dibuat: `usesCleartextTraffic=false` di manifest utama dan hanya flavor dev yang membukanya | A |
| A99 | SEC-39 | SAST/gitleaks | Hanya pemindai lokal `scripts/scan_secrets.py` yang diverifikasi di host ini; Semgrep dan gitleaks ada di `security.yml` namun belum dijalankan (`TODO(verify)`) | OPEN |
| A100 | NFR-06 | WebKit lokal | Browser WebKit butuh `libavif16`/`libmanette-0.2-0` (sudo) pada host dev; dijalankan di CI dengan `--with-deps`. Firefox dan Chromium lulus lokal | OPEN |
| A101 | NFR-02 | Flake `UnexpectedEof` pada setup DB tes | Dugaan pemicu: `max_connections` Postgres dev terlalu rendah untuk tes paralel; `infra/docker-compose.yml` kini `max_connections=300`. 2026-12-11: container dibuat ulang (`up -d postgres`; `restart` saja tidak menerapkan `command` baru), `SHOW max_connections` = 300, `cargo test --workspace -j 2` dua kali: 486 lulus 0 gagal, tanpa `UnexpectedEof` (belum bukti statistik; pantau). Flake `platform-foundation/N08` (body 2 MB): server membalas sebelum body terbaca penuh; tes mengulang hingga 3x hanya pada ECONNRESET/EPIPE | OPEN |
| A102 | ADM-ORD-01 | `GET /admin/orders` panik pada batas waktu NULL | Ekspresi `stuck` bernilai NULL bila pesanan `PENDING_SELLER`/`ACCEPTED`/`PREPARING` punya `expires_at`/`dispatch_deadline_at` NULL, lalu `get::<bool>` panik dan koneksi terputus. Ditemukan 2026-12-11 oleh E2E admin-console-C10; diperbaiki dengan `COALESCE(..., false)` di `admin_orders.rs` | CLOSED |
| A103 | ADM-CAT-01 | SUPPORT_VIEWER di `/admin/categories` | catalog-products-M03 (lama) mengharapkan halaman read-only; admin-console Gate 0 (kemudian) menetapkan Kategori = SUPER+OPS saja, sehingga SUPPORT_VIEWER mendapat "Akses ditolak" (403 `FORBIDDEN_ROLE`). Keputusan terbaru dipakai; tes M03 diperbarui (suite penuh 2026-12-12 menemukannya). Cabang `read-only` di `categories/+page.svelte` kini tak terjangkau, dibiarkan | A |
| A104 | NFR-06 / SEC-40 (N04) | Uji proxy MITM di emulator | Pinning SPKI (`validateCertificate` Dio) hanya dievaluasi setelah chain diterima trust sistem, jadi proxy mitmproxy di emulator berhenti di handshake (CA tak dipercaya) dan tidak menguji pin. Uji bermakna butuh CA mitmproxy dipercaya di flavor `dev` (`<debug-overrides>` user CA di `src/dev` + pasang CA lewat `adb root`, API HTTPS `https://10.0.2.2:8443` via `mitmdump --mode reverse`) dan `SPKI_PINS` uji yang berbeda dari SPKI proxy. Itu melonggarkan trust jaringan build dev; diputuskan pemilik. Sementara tercakup tes unit `cert_pinning_test.dart` (pin tak cocok -> `badCertificate` -> `insecure_connection_notice`). mitmproxy 12.3.1 sudah terpasang | OPEN |
| A105 | BUY-DISC-01..03, SEL-AUTH-01, SEL-STO-01, SEL-ORD-01 | Tampilan peta di APK | FRD §8 menetapkan `flutter_map` + OSM dan beberapa AC menyebut peta, tetapi tidak ada AC peta untuk pencarian toko/produk, dan APK terkirim tanpa peta sama sekali (tanpa package, API discovery tanpa koordinat, penjual mengisi lat/lng teks) | Permintaan pemilik 2026-12-12; change baru `mobile-maps` (spesifikasi + mockup). Pemilik memutuskan: koordinat toko ke pembeli dibulatkan ~100 m (`store_map_precision_m` [DERIVED]), cakupan buyer + seller, package BELUM boleh diunduh (kode menunggu persetujuan) | OPEN [VERIFY] |
| A107 | ADM-STO-01, SEC-25 (§2.2, §6.7) | Siapa boleh melihat detail KYC toko (VERIFY-002, review keamanan 2026-12-13) | FRD §6.7 menulis `GET /admin/stores` dan `/{id}` = OPS+, tetapi A78 dan tes lama membiarkan semua peran admin membaca toko (Toko terlihat semua peran). Keputusan: daftar dan detail toko tetap terbaca semua peran (nama, status, alasan, radius), sedangkan `ktp_last4` dan daftar `documents` di detail hanya untuk peran `ManageStores` (OPS, SUPER); SUPPORT_VIEWER dan DISPUTE_MEDIATOR mendapat `null` dan `[]` (prinsip data minimal; URL dokumen sudah `ManageStores`). UI menyembunyikan baris KTP dan bagian Dokumen KYC untuk peran itu. Bila pemilik ingin mengikuti §6.7 secara harfiah (403 untuk daftar/detail), ubah `list`/`detail` menjadi `require(ManageStores)` dan menu Toko menjadi SUPER+OPS | A [DERIVED] |
