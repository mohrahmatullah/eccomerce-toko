## Gate 0 decisions

### Actors and role matrix
| Role | Action | Grant/Refuse |
|---|---|---|
| SELLER | Lihat strike toko sendiri (`GET /seller/strikes`) | Grant ◐ |
| BUYER | `GET /seller/strikes`, reset strike | Refuse `403 FORBIDDEN_ROLE` |
| BUYER, SELLER | Ajukan banding (`POST /me/appeals`) saat akun terkena sanksi | Grant ◐ |
| SUPER_ADMIN | Reset strike (alasan wajib), kelola blacklist | Grant |
| OPS_ADMIN, DISPUTE_MEDIATOR | Tambah/cabut blacklist, suspend (matriks §2.2) | Grant; reset strike Refuse `403` |
| SUPPORT_VIEWER | Baca flag | Grant baca; blacklist/reset Refuse `403` |
| SYSTEM | Buat strike pada transisi, `RELEASE_COD_BAN`, `STRIKE_DECAY` | Grant |

### Data model
FRD §5.2: `strikes` (`target`, `code`, `points`, `expires_at`, `created_by`), `blacklists` (`kind` PHONE/DEVICE/KTP_HASH/IP, `value_hash`, `expires_at`), `buyer_profiles` (`trust`, `completed_orders`, `cod_blocked_until`, `avg_rating`), `gps_integrity_events`.
Tambahan `[DERIVED]`: `strikes.cancelled_at/cancelled_by/cancel_reason` (reset admin; strike dibatalkan tidak dihitung), `stores.demoted BOOLEAN`, `fraud_flags(id, kind, subject_type, subject_id, detail JSONB, status OPEN|REVIEWED, created_at)`, `account_appeals(id, user_id, reason, status OPEN|DECIDED, created_at)`.
Kode strike: `BUYER_LATE_CANCEL`, `BUYER_NO_SHOW`, `BUYER_FALSE_CLAIM`, `MOCK_GPS`, `SELLER_CANCEL`, `SELLER_AUTO_CANCEL`, `SELLER_REFUND_DEFAULT` (FRD §5.2) dan `SELLER_DISPUTE_LOST` `[DERIVED]`.
Pengaturan: dari §4.0: `strike_threshold_cod_ban`=3, `strike_threshold_suspend`=5, `cod_max_amount_new_buyer`=150000, `cod_max_amount_trusted`=1000000. `[DERIVED]` (angka dari narasi FRD, belum di tabel §4.0): `strike_threshold_blacklist`=7, `cod_ban_days`=7, `strike_decay_days`=90, `seller_demote_ratio_pct`=30, `seller_demote_min_orders`=10, `seller_demote_window_days`=14, `seller_strike_warn_threshold`=3, `seller_strike_suspend_threshold`=5, `seller_address_visible_days`=7. `[VERIFY]` (tak ada nilai di FRD; owner menetapkan sebelum apply): `cod_max_amount_regular`, `trusted_min_avg_rating`, `pattern_cancel_per_device_24h`, `pattern_accounts_per_device`, `pattern_repeat_store_cancel`, `pattern_distance_suspicious_m`.
Kebijakan visibilitas alamat: `AddressVisibility` (domain) dipakai DTO seller `order-lifecycle-handover`.

### API / contract table
| Route | Operation | Permission | Notes |
|---|---|---|---|
| GET `/seller/strikes` | strike toko sendiri | AuthSeller ◐ | tanpa parameter pemilik |
| POST `/admin/users/{id}/strikes/reset` | reset `{reason}` | SUPER_ADMIN | audit; hitung ulang efek |
| POST `/admin/users/{id}/blacklist` (milik `admin-console`, efek di sini) | tambah blacklist | OPS+, MEDIATOR | invalidasi `dev:blocked:{fp}` |
| POST `/me/appeals` | banding `{reason}` | Auth role | `[DERIVED]` |
| GET `/admin/fraud-flags` | antrean flag | semua admin baca | `[DERIVED]` |

### Errors
| Status | Code | Message | Rule |
|---|---|---|---|
| 400 | `VALIDATION_ERROR` | Alasan wajib diisi. | reset/banding tanpa alasan |
| 403 | `FORBIDDEN_ROLE` | Anda tidak berhak mengakses ini. | peran salah |
| 403 | `COD_BLOCKED` | COD Anda diblokir sampai {tanggal}. | `cod_blocked_until` > now |
| 403 | `ACCOUNT_SUSPENDED` | Akun Anda ditangguhkan sampai {tanggal}. Alasan: … | status SUSPENDED |
| 403 | `ACCOUNT_BLACKLISTED` | Akun diblokir. | hash cocok blacklist |
| 422 | `COD_LIMIT_EXCEEDED` | Nilai COD melebihi batas akun Anda (Rp…). | total > batas tier |

### Events
`strike.created {user_id, code}` → notifikasi (penjual: peringatan pada ambang). Port `StrikePort::request(code, user, order, proven_exception)` dipanggil `order-lifecycle-handover` (`BUYER_LATE_CANCEL`, `BUYER_NO_SHOW`, `SELLER_CANCEL`, `SELLER_AUTO_CANCEL`), `disputes-refunds` (`BUYER_FALSE_CLAIM`, `BUYER_NO_SHOW`, `SELLER_DISPUTE_LOST`, `SELLER_REFUND_DEFAULT`), `gps-integrity` (`MOCK_GPS`). Job: `RELEASE_COD_BAN`, `STRIKE_DECAY`.

### Test data per scenario step
| Fixture | Isi |
|---|---|
| `buyer-A..D` | tier NEW/REGULAR/TRUSTED, strike dibuat lewat helper API dengan `created_at` yang dapat diatur (Clock hook) |
| `seller-A` + `store-A` | 11 pesanan 14 hari terakhir (helper), strike 0–5 |
| `blacklist-phone`, `blacklist-device`, `blacklist-ip` | hash dibuat lewat admin API |
| `admin-super`, `admin-ops`, `admin-viewer`, `admin-mediator` | storageState |
Tiap skenario memakai nomor dan fingerprint unik; hash blacklist dibersihkan oleh fixture.

### Design system
- Design reference (ui-ux-pro-max): (gaya bersih v3: Minimalism & Swiss + Soft UI Evolution, kartu berbayangan tanpa garis, satu aksi oranye per layar) `design-system/daridanke/MASTER.md` + `tokens.css` + mockup `design-system/daridanke/mockups.html`: tidak ada layar khusus; ikuti token dan aturan umum. Implementasi harus sesuai; selisih dengan mockup adalah FAIL, bukan kosmetik. Token Tailwind/ThemeData diturunkan dari `tokens.css`.
- Styling approach: Tailwind CSS (web), `ThemeData` (Flutter); tokens file: `web/tailwind.config.ts` (PROPOSED); shared components: `Table`, `Badge`, `Alert`; reference: lihat Design reference di atas

### Pages (web)
| Role | Menu path | Route | Controls seen | Hidden | Refusal on direct URL | Tokens / components used | Breakpoints checked |
|---|---|---|---|---|---|---|---|
| SELLER | Strike | `/seller/strikes` | tabel kode, tanggal, kedaluwarsa, peringatan ambang, tautan banding | data penjual lain | sesi admin → "Anda tidak berhak mengakses halaman ini." | `Table`, `Badge`, `Alert` (token warna peringatan) | 360, 768 |

### Screens (mobile only)
| Platform | Role | Screen | Element ids (testID / accessibilityId) | States (empty/loading/error) | Hidden / refused | Permissions | Offline behaviour |
|---|---|---|---|---|---|---|---|
| android | SELLER | Strike | `strikes_list`, `strike_item_{id}`, `strikes_empty_text`, `strikes_warning_banner`, `strike_appeal_btn` | kosong "Belum ada strike", memuat, error | — | — | cache + banner |
| android | BUYER | Checkout (banner) | `cod_blocked_banner`, `checkout_place_order_btn` (disabled bila diblokir) | diblokir | tombol pesan disabled + alasan | — | — |
| android | BUYER | Rincian COD | `cod_safety_text`, `cod_amount_text` | — | — | — | — |

### Device journey (mobile only)
1. SELLER (android) membuka Strike, harus melihat daftar strike dengan kedaluwarsa; jika kosong melihat "Belum ada strike".
2. BUYER (android) yang `cod_blocked_until` aktif membuka checkout, harus melihat banner "COD Anda diblokir sampai …" dan tombol Pesan nonaktif.
3. BUYER membuka rincian COD, harus melihat teks keselamatan.

### Build & release (mobile only)
| Flavor / scheme | App id | Backend URL | Signing source | Artifact (APK/AAB) | Channel (internal / store / TestFlight) |
|---|---|---|---|---|---|
| dev | `com.daridanke.buyer` / `com.daridanke.seller` | `--dart-define=API_BASE_URL` | debug keystore | APK debug `TODO(verify)` | emulator |
| prod | idem | prod | CI secret `buyer.jks` / `seller.jks` | AAB | Play internal (aksi owner) |

### Browser journey
1. SELLER membuka `/seller/strikes`, harus melihat dua strike aktif dengan tanggal kedaluwarsa.
2. SELLER dengan 3 strike aktif, harus melihat peringatan "Satu strike lagi menangguhkan toko Anda" `[VERIFY]` redaksi; tautan "Ajukan banding".
3. Sesi admin membuka `/seller/strikes`, harus melihat penolakan.

### E2E scenarios
| Id | Type | Platform (web/android/ios) | Role | Page / screen | Steps | Expected (what the user sees) | API/DB state | Data |
|---|---|---|---|---|---|---|---|---|
| fraud-reputation-C01 | common | api | BUYER, SELLER | — | batal 301 s; auto-cancel penjual | strike dibuat | `strikes` expires 90 hari | order-accepted |
| fraud-reputation-C02 | common | api | BUYER | checkout | strike ke-3, checkout ditolak, release job | `403 COD_BLOCKED` lalu eligible | `cod_blocked_until` | buyer-A |
| fraud-reputation-C03 | common | api | BUYER | checkout | 5 pesanan selesai → REGULAR; TRUSTED 900000 | eligible | `trust` | buyer-B/C |
| fraud-reputation-C04 | common | web | SELLER | `/seller/strikes` | buka halaman | 2 strike + kedaluwarsa | — | seller-A |
| fraud-reputation-C05 | common | api | OPS_ADMIN | blacklist | blacklist perangkat; Redis mati | `403` segera | cache dihapus | blacklist-device |
| fraud-reputation-C06 | common | android | SELLER | Strike | buka layar | daftar/kosong | — | seller-A |
| fraud-reputation-C07 | common | android | BUYER | checkout | buka checkout saat diblokir | banner, tombol disabled | — | buyer-A |
| fraud-reputation-C08 | common | android | BUYER | rincian COD | buka rincian | teks keselamatan | — | order uji |
| fraud-reputation-N01 | negative | api | OPS_ADMIN, SUPPORT_VIEWER, SUPER_ADMIN | reset, blacklist | peran salah; tanpa alasan | `403`, `400` | tak berubah | buyer-A |
| fraud-reputation-N02 | negative | api | BUYER | checkout | NEW total 150001 | `422 COD_LIMIT_EXCEEDED` | tak ada order | buyer NEW |
| fraud-reputation-N03 | negative | api | BUYER | register/login | nomor blacklist; akun suspended | `403 ACCOUNT_BLACKLISTED`/`ACCOUNT_SUSPENDED` | tak ada akun | blacklist-phone |
| fraud-reputation-N04 | negative | api | BUYER | `/seller/strikes` | token buyer | `403` | — | — |
| fraud-reputation-N05 | negative | api | BUYER | banding | alasan kosong; alasan valid | `400`; `201` | `account_appeals` | buyer suspended |
| fraud-reputation-E01 | edge | api | SYSTEM | decay | strike 89/91/31 hari | aktif / tidak dihitung | baris tetap | strike backdated |
| fraud-reputation-E02 | edge | api | SYSTEM | efek pembeli | 5 strike; 7 strike | SUSPENDED; blacklist | `blacklists` | buyer-D |
| fraud-reputation-E03 | edge | api | SYSTEM | demosi | 11 pesanan 36%; 9 pesanan 56% | demoted / tidak | `stores.demoted` | seller-A |
| fraud-reputation-E04 | edge | api | SYSTEM | efek penjual | strike ke-3, ke-5 | peringatan; SUSPENDED | store status | seller-A |
| fraud-reputation-E05 | edge | api | SELLER | cancel | BUYER_UNREACHABLE terbukti | tanpa strike | — | order-accepted |
| fraud-reputation-E06 | edge | api | SYSTEM | pola | banyak batal; banyak akun | flag admin, tier turun | `fraud_flags` | device uji |
| fraud-reputation-E07 | edge | api | SELLER, ADMIN | alamat | PENDING; final + 8 hari | area kasar; tanpa alamat; admin penuh | — | order-completed |
| fraud-reputation-E08 | edge | api | SYSTEM | mock GPS | 2 vs 3 insiden/24 jam | strike hanya pada 3 | `strikes MOCK_GPS` | events |
| fraud-reputation-E09 | edge | api | SUPER_ADMIN | reset | reset dengan alasan | COD ban lepas | audit +1 | buyer-A |
| fraud-reputation-M01 | mischief | api | BUYER | register | perangkat terblokir, nomor bersih | `403` | tak ada akun | blacklist-device |
| fraud-reputation-M02 | mischief | api | BUYER | login | nomor terblokir, perangkat baru | `403` | — | blacklist-phone |
| fraud-reputation-M03 | mischief | api | SELLER | strikes | `?user_id=` penjual lain | hanya milik sendiri | — | seller-A/B |
| fraud-reputation-M04 | mischief | web | ADMIN | `/seller/strikes` | URL langsung | penolakan | — | — |
| fraud-reputation-M05 | mischief | api | BUYER | login | IP terblokir + XFF palsu | `403` | — | blacklist-ip |

### Open questions
None.

## Keputusan saat apply (2026-12-06, ditetapkan agen; konsisten dengan FRD)
- Port strike = `order_flow::request_strike` yang kini mendelegasikan ke `db::fraud::strike` (`crates/db/src/fraud.rs`, bukan `services/strikes.rs`); efek berjalan pada transaksi yang sama. Pepper HMAC blacklist ada di `OnceLock` crate `db` (`init_pepper` dari `main`).
- Tier TRUSTED butuh 20 selesai tanpa strike aktif; rating kosong tidak menghalangi, rating < 4,5 menahan di REGULAR `[ASSUMPTION]` karena rating datang di change berikutnya.
- Strike penjual tidak dipulihkan oleh reset: toko `SUSPENDED` tetap sampai ditinjau di `admin-console`. Reset pembeli memulihkan `SUSPENDED` hanya bila `status_reason='STRIKES_THRESHOLD'`.
- Auto-blacklist pada 7 strike: akun `BLACKLISTED` + hash PHONE dan DEVICE; cache perangkat bisa basi sampai 5 menit pada jalur otomatis.
- Pola "jarak mencurigakan" (`pattern_distance_suspicious_m`) belum diimplementasi (frd-review A56).
- `POST /admin/users/{id}/blacklist` (+ `/revoke`) dibuat di sini agar C05/N01 teruji; `admin-console` memperluas UI-nya. `Permission::ResetStrikes` hanya SUPER_ADMIN.
- IP tepercaya: elemen TERAKHIR `X-Forwarded-For` bila `TRUST_PROXY` (sebelumnya pertama; klien bisa memalsukan awal rantai).
- Pesan login suspend kini "Akun Anda ditangguhkan sampai {tanggal}. Alasan: {r}." (N05 auth-rbac-isolation diperbarui). `COD_BLOCKED` pada pembuatan order memuat tanggal; quote mengembalikan `eligibility.cod_blocked_until`. `COD_LIMIT_EXCEEDED` mempertahankan redaksi change cart-checkout ("Total melebihi batas COD akun Anda (Rp 150.000).").
- Sesi akun `SUSPENDED` mati (SEC), jadi banding lewat `/me/appeals` hanya untuk akun yang masih punya sesi (blokir COD, toko ditangguhkan); banding akun suspend lewat dukungan (frd-review A57).
- Demosi menghitung `AUTO_CANCELLED` + `REJECTED_BY_SELLER` (penolakan/abaikan); rasio tepat 30% tidak didemosi (strictly greater). Peringatan penjual tepat pada ambang 3 (bukan tiap strike).
- Alamat `Hidden` menyembunyikan `address_text`, `landmark`, `delivery_point` (bukan telepon) `[ASSUMPTION]`. Teks keselamatan "Bertemu penjual di tempat ramai bila memungkinkan" `[VERIFY]` redaksi final owner.
- Demosi di discovery: kunci urut + 1e12 untuk toko `demoted` (urutan jarak/rating default), tetap konsisten dengan kursor keyset.
- Tes backend digabung: `fraud_db.rs` (migrasi, setting, rollback, efek pembeli/penjual, job logic, reset, pola, mock GPS), `fraud_api.rs` (strikes, reset, banding, blacklist + cache, flags, RBAC), `fraud_rules.rs` (domain). Tes sumber IP dan guard COD dicakup E2E (M05, C02, N02).

