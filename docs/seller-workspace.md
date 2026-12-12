# Landing & ruang kerja penjual

Change `seller-landing-dashboard`. Semua metrik hanya milik toko pemanggil (`store_id` selalu dari token).

## API
| Route | Keterangan |
|---|---|
| `GET /seller/dashboard?period=today\|7d\|30d` | `{store_status, store_name, orders_today, cash_today, accept_rate, rating, active_strikes, warnings[], period}`. `period` lain 400 `VALIDATION_ERROR`. Jendela mengikuti `stores.timezone`. Toko non-ACTIVE: metrik nol. |
| `GET /seller/notifications?cursor&limit` | Baris FCM milik pemanggil, diringkas per (order, template, menit); `limit` 1-50 (default 30). |
| `POST /seller/notifications/{id}/read` | Idempoten; baris orang lain 404. |
| `POST /seller/web-push/subscribe` | Langganan Web Push (milik worker notifikasi). |

Token pembeli/admin ke `/seller/*`: 403 `FORBIDDEN_ROLE`. Tabel baru: `notification_reads` (migrasi 0029).

## Web
- `/` landing prerender (hero, manfaat, 4 langkah, radius, statistik publik, FAQ, CTA). Statistik tersembunyi bila `/api/v1/public/stats` gagal. Anggaran gzip JS/CSS 120 KB dicek `npm run lint` (`web/scripts/check-budget.mjs`).
- `/seller/dashboard`, `/seller/notifications` (polling 30 dtk, tombol suara `ddk_notif_sound`, izin Web Push).
- Service worker `/sw.js` (scope `/`): navigasi network-first, aset cache-first, `/api/` dilewati.
- Build-time: `VITE_PLAY_STORE_SELLER_URL`, `VITE_VAPID_PUBLIC_KEY`. v1 mengisi URL pertama dengan GitHub Releases: `https://github.com/mohrahmatullah/eccomerce-toko/releases/latest/download/daridanke-seller.apk` (nama berkas aset harus persis `daridanke-seller.apk`). Nilai kosong: tombol jatuh ke `#unduh-apk`. Rilis: jalankan workflow `release-seller-apk` (input `tag`, mis. `seller-v0.1.0`) setelah secret dan variabel CI terisi (header workflow).

## Flutter (mobile-seller)
- `/landing` (tanpa sesi), `/dashboard`, `/notifications`. Pilihan nada disimpan di `SecureStore` (`ddk_notif_sound`).
- Id Semantics: `landing_hero|cta_register|cta_login|web_link`, `dashboard_*`, `notif_list`, `notif_item_<i>`, `notif_mark_<i>`, `notif_read_<i>`, `notif_sound_<key>`, `notif_sound_current`.
- E2E: `bash scripts/e2e-workspace.sh all` (seed `e2e/support/seed-workspace.mjs`).
