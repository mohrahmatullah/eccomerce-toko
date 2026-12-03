## Why
COD tanpa escrow hanya aman bila pelaku berulang (pembatal sepihak, komplain palsu, penjual wanprestasi, akun ganda, GPS palsu) dikenai sanksi yang konsisten dan transparan. Dibutuhkan sistem strike, tier kepercayaan, batas COD, blacklist, dan deteksi pola (FRD G9, SYS-04, SEC-21, SEC-22, SEC-24, SEC-27).

**FRD**: SYS-04, G9, SEC-21, SEC-22, SEC-24, SEC-27.

## What Changes
- Strike transaksional (kode, poin, kedaluwarsa 90 hari), efek otomatis pembeli (COD ban 7 hari pada 3 strike/30 hari, suspend pada 5, blacklist mulai 7) dan penjual (turun peringkat, peringatan, suspend), job `RELEASE_COD_BAN` dan `STRIKE_DECAY`.
- Tier kepercayaan `NEW → REGULAR → TRUSTED` dan batas COD per tier (`cod_max_amount_*`).
- Penegakan blacklist (PHONE, DEVICE, KTP_HASH, IP) dengan cache `dev:blocked:{fp}`.
- Deteksi pola SEC-24 menghasilkan flag admin dan friksi; strike `MOCK_GPS` dari laporan `gps-integrity`.
- Visibilitas alamat dan pesan keselamatan (SEC-27).
- Endpoint `GET /seller/strikes`, `POST /admin/users/{id}/strikes/reset` (SUPER_ADMIN), `POST /me/appeals` `[DERIVED]`; layar Strike di APK/Web Penjual; banner COD diblokir di APK Pembeli.

## Non-goals
- UI daftar pembeli/penjual, tombol suspend/blacklist/blokir perangkat → `admin-console` (ADM-USR-01); change ini menyediakan aturan dan efek.
- Barang terlarang SEC-28 → `catalog-products`; mock GPS deteksi SEC-10..15 → `gps-integrity`; SEC-20 (OTP wajib, max 3 akun/perangkat) → `auth-rbac-isolation`.
- Rating penjual → pembeli: FRD G9 menyebut "rating dua arah" tanpa endpoint atau kriteria; ditunda `[ASSUMPTION]` sampai owner mendefinisikan (kolom `buyer_profiles.avg_rating` sudah ada).
- Pelaporan toko/penjual (`report`) v1.1 (FRD SEC-26, §7.8).

## Impact
- Pages per role: SELLER: `/seller/strikes`; ADMIN: tanpa halaman baru (flag antrean dan aksi dimiliki `admin-console`).
- APIs / events / data: `GET /seller/strikes`, `POST /admin/users/{id}/strikes/reset`, `POST /me/appeals`, `GET /admin/fraud-flags` `[DERIVED]`; tabel `strikes`, `blacklists`, `buyer_profiles` (trust, `cod_blocked_until`), `fraud_flags`, `account_appeals` `[DERIVED]`; event `strike.created` → notifikasi; job `RELEASE_COD_BAN`, `STRIKE_DECAY`.
- Modules called: `order-lifecycle-handover` (strike dari T7/T8/T9/T12), `disputes-refunds` (T18, T19, refund default), `gps-integrity` (insiden), `cart-checkout-cod` (guard COD), `discovery-radius` (demosi), `auth-rbac-isolation` (login/registrasi), `notifications-worker` (outbox, runner).
- Builds on: `platform-foundation`, `auth-rbac-isolation`.
- Platforms: web (Playwright), api (Playwright `request`), android (Maestro: layar Strike seller, banner COD pembeli, pesan keselamatan).
- E2E scenarios: 8 C, 5 N, 9 E, 5 M (Playwright web/API; Maestro android: C06, C07, C08).

## Risks
- Ambang SEC-24 tidak ada di FRD: pengaturan `[VERIFY]` ditetapkan owner sebelum apply, default aman (flag saja, tanpa blokir otomatis).
- False positive menghukum pengguna sah: jalur banding, reset SUPER_ADMIN, flag bukan blokir untuk pola.
- Redis mati menyebabkan cek blokir lambat: fallback DB dan uji.
