# Roadmap implementasi DariDanKe

Sumber: `FRD.md` v1.0. Status saat ini: 16 change sudah ditulis dan lolos `openspec validate --all --strict`. Belum ada kode, build, atau test. Semua tugas `[ ]`.

## Mulai dari mana

**Mulai dari change 1: `platform-foundation`.** Semua change lain bergantung padanya: migrasi database, seed setting, envelope dan kode error, rate limit, idempotensi, dan infra (Postgres+PostGIS, Redis, MinIO).

Urutan kerja yang disarankan (satu gelombang boleh berjalan paralel):

| Gelombang | Change | Alasan |
|---|---|---|
| 1 | `platform-foundation` | Fondasi, tidak bergantung pada apa pun |
| 2 | `auth-rbac-isolation`, `notifications-worker` | Keduanya hanya butuh change 1; auth membuka semua endpoint, worker membuka outbox, job, dan WA |
| 3 | `media-upload-pipeline`, `gps-integrity` | Butuh auth; dibutuhkan onboarding toko dan checkout |
| 4 | `store-onboarding-kyc` | Butuh media dan GPS; toko aktif dibutuhkan semua alur dagang |
| 5 | `catalog-products` → `discovery-radius` → `cart-checkout-cod` | Rantai berurutan: produk, lalu pencarian, lalu checkout (T1) |
| 6 | `order-lifecycle-handover` | Inti state machine dan PIN serah-terima (T2–T15) |
| 7 | `disputes-refunds`, `fraud-reputation`, `seller-landing-dashboard`, `buyer-profile-reviews-privacy` | Semua butuh pesanan; saling bebas, bisa paralel |
| 8 | `admin-console` | Membungkus fitur admin dari change lain (butuh 2, 9, 11) |
| 9 | `hardening-release` | Audit lintas change, CI/CD, build APK/AAB bertanda tangan |

Catatan: di rencana awal `admin-console` ditulis bergantung pada 2 dan 11. Pemantauan pesanan (ADM-ORD-01) dimiliki change 9, jadi tempatkan `admin-console` setelah change 9 dan 11.

## Sebelum menulis kode (hari pertama)

1. Pasang toolchain. Saat dicek (2026-12-02) hanya `node` dan `openspec` yang ada.
   - Rust (`rustup`), `sqlx-cli`, Docker.
   - Flutter, Android SDK (`adb`, `emulator`), Maestro.
   - Playwright: `npm i -D @playwright/test && npx playwright install --with-deps chromium`.
2. Scaffold monorepo sesuai FRD §8: `backend/`, `mobile-buyer/`, `mobile-seller/`, `web/`, `infra/`, `openapi/`.
3. Setelah manifest ada, verifikasi semua baris `TODO(verify)` di `CLAUDE.md` terhadap `Cargo.toml`, `package.json`, dan `pubspec.yaml`.
4. `git init` (repo ini belum git), lalu cabang `feature/platform-foundation`.

## Cara mengerjakan satu change

1. Baca `openspec/changes/<change>/design.md`. Keputusan Gate 0 ada di sana.
2. Tutup semua item `[VERIFY]` yang disebut change itu. Tidak boleh ada pertanyaan terbuka saat `apply`.
3. Kerjakan `tasks.md` berurutan: tulis test dulu, lihat gagal, baru implementasi. Maksimal 2 jam per tugas.
4. Centang tugas hanya dengan bukti: `Verified <tanggal> on <commit>: <hasil>`.
5. Playwright dan Maestro dijalankan dua kali sebelum dicentang.
6. Gerbang merge: suite penuh + `openspec/definition-of-done.md` lulus.
7. `openspec validate <change> --strict`, lalu `openspec archive <change>`.

## Keputusan yang sudah final

- Desain: logo, token, mockup, dan komponen tabel di `design-system/daridanke/` disetujui (2026-12-02). Layar baru dirancang dengan skill `ui-ux-pro-max` dulu, lalu ditambahkan ke `mockups.html`.
- E2E mobile memakai Maestro. Playwright untuk web dan API.
- T14 (`OUT_FOR_DELIVERY → DISPUTED`) hanya untuk pembeli.
- T21 ditambahkan: `DELIVERY_FAILED` non-final selama 24 jam, lalu final lewat job `FINALIZE_DELIVERY_FAILED`.
- iOS di luar cakupan v1 (FRD §7.8).
- Daftar lengkap: `openspec/frd-review.md` (R1–R2, A1–A27).

## Item `[VERIFY]` yang perlu jawaban pemilik

| Item | Dibutuhkan oleh |
|---|---|
| Sertifikat SHA-256 kedua keystore (`PLAY_INTEGRITY_CERT_SHA256_BUYER`, `_SELLER`) | `gps-integrity` |
| Daftar kode provinsi KTP | `store-onboarding-kyc` |
| `seller_offline_after_min` (default sementara 120) | `store-onboarding-kyc` |
| Isi `prohibited_keywords` | `catalog-products` |
| Batas COD tier `REGULAR` (`cod_max_amount_regular`) | `cart-checkout-cod`, `fraud-reputation` |
| Mekanisme bukti alasan `BUYER_UNREACHABLE` | `order-lifecycle-handover`, `fraud-reputation` |
| Provider SMS fallback | `auth-rbac-isolation` |
| Akun WhatsApp Business dan template disetujui Meta | `notifications-worker`, go-live |

## Nilai `[DERIVED]` yang perlu ditinjau

Fork menambahkan setting, tabel, dan kode error yang tidak ada di FRD, antara lain `integrity_mode`, `store_location_change_cooldown_days`, `delivery_failed_contest_hours`, tabel `fraud_flags`, `wa_opt_outs`, `store_onboarding_drafts`, dan kode `DEVICE_ACCOUNT_LIMIT`, `REAUTH_REQUIRED`. Daftar lengkap: `openspec/frd-traceability.md` bagian Derived. Setujui atau hapus sebelum `apply` change terkait.

## Referensi

| File | Isi |
|---|---|
| `CLAUDE.md` | Stack, perintah, aturan kerja |
| `openspec/frd-traceability.md` | Id FRD → change → requirement → skenario → file test (202/204 terencana, 2 ditunda) |
| `openspec/frd-review.md` | Masalah FRD, keputusan, asumsi |
| `openspec/definition-of-done.md` | Kriteria selesai |
| `openspec/changes/<change>/` | `proposal.md`, `design.md`, `tasks.md`, `specs/` |
