# Urutan implementasi (FRD §8.5)

Urutan yang disarankan FRD §8.5, dipetakan ke change OpenSpec dan status aktual (2026-12-11). Status per id FRD ada di `openspec/frd-traceability.md`.

| Langkah FRD §8.5 | Change | Catatan |
|---|---|---|
| 1. infra, migrasi, seed | `platform-foundation` | compose Postgres+PostGIS, Redis, RustFS (MinIO tidak dapat lagi ditarik, dicek 2026-12-03) |
| 2. backend: config, error, auth | `auth-rbac-isolation`, `gps-integrity`, `media-upload-pipeline` | OTP, token EdDSA, integrity (STUB di dev, REAL di prod) |
| 2. domain `order_state` + tes | `order-lifecycle-handover` | T1-T21, tes properti dan paritas dengan trigger DB (`foundation_order_trigger.rs`) |
| 2. geo, produk, toko, checkout | `store-onboarding-kyc`, `catalog-products`, `discovery-radius`, `cart-checkout-cod` | |
| 2. handover PIN | `order-lifecycle-handover` | PIN tidak pernah ke WA, penjual, atau log |
| 2. worker dan outbox WA/FCM | `notifications-worker` | 19 jenis job, `SKIP LOCKED` |
| 2. sengketa/refund, admin, webhook | `disputes-refunds`, `fraud-reputation`, `admin-console` | |
| 3. Web Admin dan Web Seller | `admin-console`, `seller-landing-dashboard` | klien dari OpenAPI |
| 4. APK Penjual lalu Pembeli | semua change dengan platform android | model Dart dibangkitkan dari `openapi.json` |
| 5. E2E lintas sistem | `hardening-release` | matriks RBAC, token silang, balapan, Redis mati, cabut sesi massal |

Urutan penyatuan: `feature/<change>` ke `develop`, CI penuh pada PR `develop` ke `main`.
