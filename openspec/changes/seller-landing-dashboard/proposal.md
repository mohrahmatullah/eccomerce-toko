## Why
Calon penjual perlu halaman pertama yang meyakinkan sebelum login, dan penjual aktif perlu dashboard serta pusat notifikasi yang identik di APK Penjual dan Web Mobile (`/seller`, FRD §4.2 paritas fitur). Tanpa landing yang cepat dan tahan offline serta dashboard yang hanya memuat data toko sendiri, penjual tidak mendapat nilai awal dan tidak memantau operasional. FRD: SEL-LND-01, SEL-DASH-01, SEL-NTF-01.

## What Changes
- Landing SvelteKit (SSR/prerender, SEO/OG, WCAG AA, sticky CTA, FAQ, statistik dari `/public/stats`) dan layar landing di APK Penjual (Flutter).
- Shell PWA `/seller` (manifest, `sw.js`, cache shell offline).
- Halaman sesi web penjual (login, lupa password) sebagai UI atas endpoint auth milik `auth-rbac-isolation`.
- Dashboard `GET /seller/dashboard` + halaman web + layar APK.
- Pusat notifikasi (daftar, tandai dibaca) dan pengaturan suara; UI langganan Web Push; API `GET /seller/notifications`, `POST /seller/notifications/{id}/read` [DERIVED].
- Tautan "Unduh APK Penjual (Play Store)" dan "Gunakan versi web".

## Non-goals
- Pengiriman notifikasi (outbox, FCM, WA, Web Push sender): `notifications-worker`.
- Endpoint auth, OTP, sesi: `auth-rbac-isolation`.
- Heartbeat penjual dan data toko: `store-onboarding-kyc`.
- Testimoni statik: hanya statistik dinamis dari API (tidak ada konten testimoni di FRD).
- Render banner pengumuman: tidak dimiliki change ini.

## Impact
- Pages per role: publik: `/` landing, `/seller/login`, `/seller/forgot`; SELLER: `/seller/dashboard`, `/seller/notifications`.
- APIs / events / data: `GET /seller/dashboard`, `GET /seller/notifications`, `POST /seller/notifications/{id}/read` [DERIVED], konsumsi `GET /public/stats` dan `PUT /seller/web-push/subscribe`; tabel `notification_reads` [DERIVED] atas `notification_outbox`.
- Modules called: auth (sesi), notifications-worker (outbox, Web Push), store-onboarding-kyc (status toko).
- Builds on: `auth-rbac-isolation`, `store-onboarding-kyc`, `notifications-worker`, `platform-foundation`.
- Platforms: web, android; screens per role: SELLER: Landing, Dashboard, Notifikasi, Pengaturan suara.
- E2E scenarios: 9 C, 5 N, 6 E, 4 M (Playwright web/API; Maestro android untuk C06–C08).

## Risks
- LCP < 2,5 dtk di 4G tidak stabil di CI: diukur dengan emulasi jaringan Playwright dan anggaran bundle [DERIVED parameter emulasi].
- Rumus `cash_today` dan zona waktu: ditetapkan di design.md [ASSUMPTION].
- URL Play Store belum ada: konfigurasi `PLAY_STORE_SELLER_URL` [VERIFY].
