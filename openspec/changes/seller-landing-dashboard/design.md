## Gate 0 decisions
### Actors and role matrix
| Role | Action | Grant/Refuse |
|---|---|---|
| Publik | Landing, login, lupa password | Grant |
| SELLER (toko ACTIVE) | Dashboard, notifikasi, suara, Web Push | Grant (hanya data tokonya) |
| SELLER (toko PENDING_REVIEW/REJECTED/SUSPENDED) | Dashboard | Grant, hanya status verifikasi; metrik nol |
| BUYER / ADMIN token | `/seller/*` API | Refuse 403 `FORBIDDEN_ROLE` (audience salah: `AUDIENCE_MISMATCH`) |
| Tanpa sesi | halaman `/seller/*` terproteksi | Redirect ke `/seller/login` |

### Data model
- Tanpa tabel baru untuk dashboard (baca `orders`, `stores`, `strikes`).
- `notification_reads(user_id UUID, outbox_id UUID, read_at TIMESTAMPTZ, PK(user_id, outbox_id))` [DERIVED]; daftar notifikasi = `notification_outbox` dengan `to_user_id = auth` dan `channel='FCM'`.
- Preferensi suara: lokal perangkat (SharedPreferences / `localStorage`), tidak ke server.
- Formula [ASSUMPTION]: `orders_today` = order toko yang dibuat hari ini pada `stores.timezone`; `cash_today` = jumlah `total_amount` order `DELIVERED_PAID`/`COMPLETED` dengan `delivered_at` hari ini; `accept_rate` = `stores.accept_rate_30d`; `rating` = `stores.rating_avg`; `active_strikes` = strike seller belum kedaluwarsa.

### API / contract table
| Route | Operation | Permission | Notes |
|---|---|---|---|
| GET `/seller/dashboard?period=` | `{store_status, orders_today, cash_today, accept_rate, rating, active_strikes, warnings[]}` | `AuthSeller` | `period` ∈ `today`,`7d`,`30d` [DERIVED enum]; `store_id` selalu dari token |
| GET `/seller/notifications?cursor&limit` | daftar | `AuthSeller` | [DERIVED], keyset |
| POST `/seller/notifications/{id}/read` | tandai dibaca | `AuthSeller` | milik sendiri; lain = 404 |
| GET `/public/stats` | statistik landing | publik | dikonsumsi; cache 10 mnt (FRD §6.4) |
| PUT `/seller/web-push/subscribe` | langganan | `AuthSeller` | dikonsumsi; milik `notifications-worker` |

### Errors
| Status | Code | Message (id-ID) | Rule |
|---|---|---|---|
| 400 | `VALIDATION_ERROR` | Input tidak valid. | `period` di luar enum |
| 403 | `FORBIDDEN_ROLE` | Anda tidak memiliki izin untuk tindakan ini. | token bukan SELLER |
| 403 | `ROLE_MISMATCH` | Akun ini bukan akun penjual. | [DERIVED teks] login pembeli di halaman penjual |
| 403 | `AUDIENCE_MISMATCH` | Sesi tidak berlaku untuk aplikasi ini. | cookie/token admin |
| 404 | `NOT_FOUND` | Data tidak ditemukan. | notifikasi milik orang lain |

### Events
- Konsumsi: baris `notification_outbox` baru muncul di daftar pada polling berikutnya (interval 30 dtk di layar aktif [DERIVED]).
- Tidak mempublikasikan event.

### Test data per scenario step
Penjual uji `seller-<uuid8>` dengan toko ACTIVE (fixture), 3 order hari ini (1 `DELIVERED_PAID` Rp30.000, 1 `PENDING_SELLER`, 1 `AUTO_CANCELLED`), 2 baris outbox FCM, 1 strike; penjual kedua untuk IDOR; penjual `PENDING_REVIEW`; pembeli dan admin untuk M-scenario. `/public/stats` di-mock lewat `page.route` untuk E01.

### Design system
- Design reference (ui-ux-pro-max): (gaya bersih v3: Minimalism & Swiss + Soft UI Evolution, kartu berbayangan tanpa garis, satu aksi oranye per layar) `design-system/daridanke/MASTER.md` + `tokens.css` + mockup `design-system/daridanke/mockups.html`: APK Penjual layar 1 (landing). Implementasi harus sesuai; selisih dengan mockup adalah FAIL, bukan kosmetik. Token Tailwind/ThemeData diturunkan dari `tokens.css`. Logo: `design-system/daridanke/logo/`.
- Styling approach: Tailwind CSS; tokens file: `web/tailwind.config.ts` (PROPOSED: `brand`, `surface`, `fg`, `line`, `success`, `danger`; breakpoint `sm`/`md`/`lg`, mulai 320 px); shared components: `Button`, `Hero`, `FeatureCard`, `Stepper`, `Faq`, `StatTile`, `NotificationItem`, `Toast`; Flutter: `ThemeData` di `lib/core/theme/`; reference: lihat Design reference di atas

### Pages (web)
| Role | Menu path | Route | Controls seen | Hidden | Refusal on direct URL | Tokens / components used | Breakpoints checked |
|---|---|---|---|---|---|---|---|
| Publik | Beranda | `/` | hero, 4 keunggulan, 4 langkah, ilustrasi radius, statistik, FAQ, CTA sticky "Daftar Sekarang"/"Masuk", unduh APK, "Gunakan versi web" | statistik bila API gagal | n/a | `Hero`, `Stepper`, `Faq`, `StatTile`, `brand` | 320, md, lg |
| Publik | Masuk | `/seller/login`, `/seller/forgot` | form nomor+password, link lupa | n/a | n/a | `Button`, `Input` | 320, lg |
| SELLER | Dashboard | `/seller/dashboard` | 5 kartu metrik, peringatan, filter periode | metrik bila toko belum ACTIVE (diganti status verifikasi) | redirect login bila tanpa sesi | `StatTile`, `Badge` | 320, lg |
| SELLER | Notifikasi | `/seller/notifications` | daftar, tandai dibaca, toggle suara, tombol aktifkan notifikasi | n/a | redirect login | `NotificationItem`, `Toast` | 320, lg |

### Screens (mobile only)
| Platform | Role | Screen | Element ids (testID / accessibilityId) | States (empty/loading/error) | Hidden / refused | Permissions | Offline behaviour |
|---|---|---|---|---|---|---|---|
| android | Publik | Landing | `landing_hero`, `landing_cta_register`, `landing_cta_login`, `landing_web_link` | n/a | n/a | none | tampil statis |
| android | SELLER | Dashboard | `dashboard_orders_today`, `dashboard_cash_today`, `dashboard_accept_rate`, `dashboard_rating`, `dashboard_strikes`, `dashboard_status_banner` | loading, error + retry, kosong | metrik disembunyikan bila toko belum ACTIVE | none | data terakhir + banner offline |
| android | SELLER | Notifikasi | `notif_list`, `notif_item_<index>`, `notif_sound_toggle`, `notif_sound_picker` | kosong, error | n/a | `POST_NOTIFICATIONS` | daftar tersimpan terakhir |

### Device journey (mobile only)
1. Calon penjual membuka APK Penjual di android, harus melihat `landing_hero` dan tombol Daftar/Masuk.
2. Penjual login (helper Maestro), membuka Dashboard, harus melihat nilai metrik fixture.
3. Penjual membuka Notifikasi, menandai satu dibaca, mengubah suara, harus melihat penanda dibaca dan pilihan tersimpan setelah app dimulai ulang.

### Build & release (mobile only)
| Flavor / scheme | App id | Backend URL | Signing source | Artifact (APK/AAB) | Channel |
|---|---|---|---|---|---|
| dev | `com.daridanke.seller` | `--dart-define=API_BASE_URL` (throwaway) | debug keystore | `mobile-seller/build/app/outputs/flutter-apk/app-dev-debug.apk` TODO(verify) | lokal/CI |
| prod | `com.daridanke.seller` | prod | CI secret `seller.jks` | AAB | Play internal (at owner's go) |

### Browser journey
1. Pengunjung membuka `/` di 320 px: hero, keunggulan, CTA sticky; mematikan jaringan lalu muat ulang: halaman shell tetap tampil.
2. Pengunjung menekan "Masuk", login penjual: diarahkan ke `/seller/dashboard` dan melihat kartu metrik.
3. Penjual membuka Notifikasi, menandai dibaca, menyalakan/mematikan suara, mengklik "Aktifkan notifikasi" lalu menolak izin: melihat petunjuk.
4. Akun pembeli login di `/seller/login`: pesan "Akun ini bukan akun penjual."

### E2E scenarios
| Id | Type | Platform | Role | Page / screen | Steps | Expected (what the user sees) | API/DB state | Data |
|---|---|---|---|---|---|---|---|---|
| seller-landing-dashboard-C01 | common | web | publik | `/` | buka, cek bagian, CTA | hero, 4 keunggulan, FAQ, CTA | n/a | stats mock |
| seller-landing-dashboard-C02 | common | web | SELLER | `/seller/dashboard` | buka | 5 metrik sesuai fixture | dashboard 200 | order seed |
| seller-landing-dashboard-C03 | common | web | SELLER | `/seller/notifications` | buka, tandai dibaca | item ditandai | `notification_reads` +1 | outbox seed |
| seller-landing-dashboard-C04 | common | web | SELLER | notifikasi | toggle suara, muat ulang | pilihan tersimpan | local | n/a |
| seller-landing-dashboard-C05 | common | web | SELLER | `/seller/login` | login | masuk dashboard | sesi aktif | seller |
| seller-landing-dashboard-C06 | common | android | publik | Landing | buka app | `landing_hero`, CTA | n/a | n/a |
| seller-landing-dashboard-C07 | common | android | SELLER | Dashboard | login, buka | metrik fixture | n/a | seller |
| seller-landing-dashboard-C08 | common | android | SELLER | Notifikasi | tandai, ubah suara | tersimpan | read +1 | outbox |
| seller-landing-dashboard-C09 | common | web | publik | `/` | cek manifest dan SW | installable, SW aktif | n/a | n/a |
| seller-landing-dashboard-N01 | negative | api | BUYER token | GET dashboard | panggil | 403 `FORBIDDEN_ROLE` | n/a | token buyer |
| seller-landing-dashboard-N02 | negative | web | tanpa sesi | `/seller/dashboard` | buka | redirect login | n/a | n/a |
| seller-landing-dashboard-N03 | negative | api | SELLER | GET dashboard | `period=1y` | 400 `VALIDATION_ERROR` | n/a | seller |
| seller-landing-dashboard-N04 | negative | web | BUYER | `/seller/login` | login akun pembeli | "Akun ini bukan akun penjual." | tidak ada sesi | buyer |
| seller-landing-dashboard-N05 | negative | api | SELLER | POST read | id notifikasi milik lain | 404 `NOT_FOUND` | tidak berubah | 2 seller |
| seller-landing-dashboard-E01 | edge | web | publik | `/` | `/public/stats` gagal | bagian statistik tersembunyi, tanpa error | n/a | route mock |
| seller-landing-dashboard-E02 | edge | web | publik | `/` | offline setelah kunjungan pertama | shell statis tampil | n/a | n/a |
| seller-landing-dashboard-E03 | edge | web | SELLER | dashboard | tanpa order | semua metrik 0 | n/a | seller baru |
| seller-landing-dashboard-E04 | edge | web | SELLER | dashboard | toko PENDING_REVIEW | status verifikasi, tanpa metrik | n/a | seller pending |
| seller-landing-dashboard-E05 | edge | web | SELLER | notifikasi | tolak izin push | petunjuk "Izin notifikasi ditolak" | tidak ada langganan | n/a |
| seller-landing-dashboard-E06 | edge | web | publik | `/` | emulasi 4G (jaringan terbatas) | LCP < 2500 ms | n/a | n/a |
| seller-landing-dashboard-M01 | mischief | api | BUYER token | GET notifications | panggil | 403 `FORBIDDEN_ROLE` | n/a | token buyer |
| seller-landing-dashboard-M02 | mischief | web | ADMIN cookie | `/seller/dashboard` | buka | 403 `AUDIENCE_MISMATCH` | n/a | admin |
| seller-landing-dashboard-M03 | mischief | api | SELLER | GET dashboard | tambah `store_id` toko lain | data tetap toko sendiri | n/a | 2 seller |
| seller-landing-dashboard-M04 | mischief | api | SELLER | GET dashboard | `period=today'; DROP` | 400 `VALIDATION_ERROR` | tidak berubah | seller |

Test file: `e2e/tests/seller-landing-dashboard/<id>.spec.ts` (web/api); `.maestro/flows/seller-landing-dashboard/<id>.yaml` (C06, C07, C08; appId `com.daridanke.seller`).

### Open questions
None.

## Keputusan saat apply (2026-12-06, ditetapkan agen; konsisten dengan FRD)
- Config build-time web: `VITE_PLAY_STORE_SELLER_URL` (tautan APK; tanpa nilai jatuh ke `#unduh-apk`) dan `VITE_VAPID_PUBLIC_KEY`. SvelteKit 3 tidak punya `$env/dynamic/public`, jadi dipakai `import.meta.env.VITE_*`. URL Play Store nyata dari pemilik (0.2) `[VERIFY]`.
- Daftar notifikasi = baris `notification_outbox` kanal FCM milik pemanggil, diringkas per (order, template, menit) dengan `DISTINCT ON`, keyset `created_at,id`; `read` berasal dari `notification_reads`; tandai dibaca idempoten, baris orang lain 404.
- Dasbor: `period` today/7d/30d; awal jendela = awal hari di `stores.timezone` dikurangi (hari-1); `cash_today` dijumlah menurut `delivered_at`. Toko non-ACTIVE: metrik nol, `rating`/`accept_rate` null, peringatan `STORE_SUSPENDED`. `STRIKE_WARNING` bila strike aktif mencapai ambang peringatan. `store_id` di query diabaikan. `accept_rate` sudah persen (0-100).
- Langganan Web Push memakai `POST /seller/web-push/subscribe` (rancangan awal menulis PUT; route yang ada POST).
- Service worker scope `/`, ikon hanya SVG (PNG untuk instalabilitas penuh dicatat di frd-review A63). SW melewati `/api/` dan non-GET; navigasi network-first, aset cache-first.
- Preferensi suara lokal saja: `localStorage` (web) dan `SecureStore` kunci `ddk_notif_sound` (Flutter); tidak ke server (sesuai design).
- Sesi ADMIN membuka `/seller/dashboard|notifications|strikes` melihat penolakan di layar, bukan redirect (daftar `ADMIN_DENIED`).
- Flutter: layar sambutan `/landing` menjadi tujuan tanpa sesi (sebelumnya `/login`); subflow Maestro `login.yaml` mengetuk `landing_cta_login` bila tampil. CTA "Daftar" mengarah ke login karena belum ada layar pendaftaran akun di app maupun web (A62). Tautan "Gunakan versi web" memakai `--dart-define=SELLER_WEB_URL`.
- Nada notifikasi Flutter (bawaan/lonceng/senyap) baru pilihan tersimpan; pemutaran nada kanal FCM di perangkat belum dibuat (frd-review A64).
