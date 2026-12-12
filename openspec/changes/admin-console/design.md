## Gate 0 decisions
### Actors and role matrix
Sub-peran dan izin menu (✔ grant, ✖ refuse 403 `FORBIDDEN_ROLE`; sumber FRD §2.2 dan §6.7; sel bertanda * = [ASSUMPTION] karena FRD tidak eksplisit):

| Menu / aksi | SUPER_ADMIN | OPS_ADMIN | DISPUTE_MEDIATOR | SUPPORT_VIEWER |
|---|---|---|---|---|
| Dashboard | ✔ | ✔ | ✔ | ✔ |
| Pembeli (lihat) | ✔ | ✔ | ✔ | ✔ |
| Pembeli suspend/aktifkan/blacklist | ✔ | ✔ | ✔ | ✖ |
| Reset strike (tombol) | ✔ | ✖ | ✖ | ✖ |
| Pengaturan global (baca/ubah/rollback) | ✔ | ✖ | ✖ | ✖ |
| Kelola admin | ✔ | ✖ | ✖ | ✖ |
| Audit log | ✔ | ✖ | ✖ | ✖ |
| Laporan CSV | ✔ | ✔ | ✖ | ✖ |
| Pengumuman | ✔ | ✔* | ✖* | ✖* |
| Toko, Pesanan, Sengketa, Log WA, Template WA, Kategori, Ulasan (tautan saja) | menurut change pemilik; Toko/Template/Kategori/Ulasan: SUPER+OPS; Pesanan/Log WA: semua; Sengketa: SUPER+MEDIATOR | | | |

Untuk Toko, mediator ✖* dan SUPPORT_VIEWER ✖ (OPS+ di §6.7).

### Data model
- `system_settings(key, value JSONB, description, updated_by, updated_at)` dan `system_settings_history` (FRD §5.2). Registri skema di kode (`settings_schema`) memuat tipe + rentang dari FRD §4.0; nilai tidak diketik ulang di sini.
- `admin_audit_logs` (FRD §5.2), append-only (`REVOKE UPDATE, DELETE`).
- `announcements(id UUID PK, title TEXT 3–80, body TEXT ≤300, severity TEXT IN ('INFO','WARNING'), audience TEXT IN ('BUYER','SELLER','ALL'), starts_at, ends_at, is_active, created_by, created_at)` [DERIVED].
- Re-auth: token pendek HMAC `X-Reauth-Token` berlaku `reauth_ttl_sec` (default 300) [DERIVED], tidak disimpan di DB; terikat `admin_id` + `jti`.

### API / contract table
| Route | Operation | Permission | Notes |
|---|---|---|---|
| GET `/admin/dashboard/summary` | KPI | semua sub-peran | ADM-DASH-01 |
| GET `/admin/buyers`, `/admin/buyers/{id}` | list/detail | semua baca | cursor, `q` |
| POST `/admin/users/{id}/suspend` `/activate` `/blacklist` | aksi | SUPER, OPS, MEDIATOR | `{reason, until?}`, reason wajib |
| POST `/admin/users/{id}/devices/{device_id}/block` | blokir perangkat | SUPER, OPS, MEDIATOR | [DERIVED] path |
| POST `/admin/users/{id}/strikes/reset` | tombol | SUPER | diimplementasi `fraud-reputation` |
| GET/PUT `/admin/settings`, `/admin/settings/{key}` | baca/ubah | SUPER | body `{value, expected_updated_at}`; wajib `X-Reauth-Token` |
| GET `/admin/settings/{key}/history`, POST `…/rollback` | riwayat/rollback | SUPER | rollback wajib re-auth |
| POST `/admin/auth/reauth` | `{totp_code}` → `{reauth_token, expires_in}` | semua sub-peran | [DERIVED] |
| GET/POST/PUT `/admin/admins` | kelola admin | SUPER | + `POST /admin/admins/{id}/deactivate`, `/reset-2fa` [DERIVED] |
| GET `/admin/audit-logs` (+`?format=csv`) | baca/ekspor | SUPER | read-only |
| GET `/admin/reports/orders.csv`, `/stores.csv`, `/cancellations.csv` | ekspor | SUPER, OPS | cancellations [DERIVED] |
| GET/POST/PUT/DELETE `/admin/announcements` | CRUD | SUPER, OPS | [DERIVED] |
| GET `/public/announcements` | aktif sekarang | publik | [DERIVED] |

### Errors
| Status | Code | Message (id-ID) | Rule |
|---|---|---|---|
| 400 | `VALIDATION_ERROR` | Input tidak valid. | alasan kosong, nilai di luar rentang, `ends_at` < `starts_at` |
| 401 | `REAUTH_REQUIRED` | Verifikasi ulang diperlukan. | [DERIVED] aksi sensitif tanpa/kedaluwarsa `X-Reauth-Token` |
| 403 | `FORBIDDEN_ROLE` | Anda tidak memiliki izin untuk tindakan ini. | sub-peran tidak berhak |
| 403 | `AUDIENCE_MISMATCH` | Sesi tidak berlaku untuk aplikasi ini. | token non-admin |
| 403 | `CSRF_INVALID` | Token CSRF tidak valid. | [DERIVED] mutasi tanpa `X-CSRF-Token` |
| 404 | `NOT_FOUND` | Data tidak ditemukan. | key tanpa riwayat, id tidak ada |
| 409 | `ALREADY_EXISTS` | Data sudah ada. | email admin duplikat |
| 409 | `VERSION_CONFLICT` | Data telah diubah pihak lain. Muat ulang. | `expected_updated_at` basi |
| 409 | `LAST_SUPER_ADMIN` | Super admin terakhir tidak dapat dinonaktifkan. | [DERIVED] |
| 422 | `OTP_INVALID` | Kode verifikasi salah. | TOTP re-auth salah |

### Events
- `settings.changed {key}`: hapus `cfg:{key}`, publish `ch:settings`.
- Setiap aksi mutasi menulis `admin_audit_logs` dalam transaksi yang sama (`before`, `after`, `reason`, `ip`).

### Test data per scenario step
Fixture `e2e/fixtures/admin.ts` membuat satu admin per sub-peran dengan email `e2e-<role>-<uuid8>@example.test` dan TOTP secret uji; pembeli `buyer-<uuid8>` (+62812…); setting uji `radius_global_max_m` (rentang FRD §4.0: 2000–25000); order uji untuk KPI dan CSV; satu pembeli dengan nama berawalan `=` untuk E04. Setiap test memakai nama unik agar paralel.

### Design system
- Design reference (ui-ux-pro-max): (gaya bersih v3, sidebar admin hijau tua: Minimalism & Swiss + Soft UI Evolution, kartu berbayangan tanpa garis, satu aksi oranye per layar) `design-system/daridanke/MASTER.md` + `tokens.css` + mockup `design-system/daridanke/mockups.html`: Web Admin layar 1 (dashboard). Implementasi harus sesuai; selisih dengan mockup adalah FAIL, bukan kosmetik. Token Tailwind/ThemeData diturunkan dari `tokens.css`. Tabel: komponen `DataTable` (spesifikasi di mockup Web Admin 1 dan 2; token `--table-*` di `tokens.css`). Sidebar admin hijau tua (`--sidebar-*` di tokens.css), top bar dengan breadcrumb dan avatar.
- Styling approach: Tailwind CSS; tokens file: `web/tailwind.config.ts` (PROPOSED: warna `brand`, `surface`, `line`, `fg`, `danger`, `success`, `warning`; breakpoint `sm`, `md`, `lg`); shared components: `Button`, `Input`, `Modal`, `Table`, `Badge`, `ReauthModal`, `ConfirmDialog`, `NavMenu`; reference: lihat Design reference di atas (tidak ada mock di FRD).

### Pages (web)
| Role | Menu path | Route | Controls seen | Hidden | Refusal on direct URL | Tokens / components used | Breakpoints checked |
|---|---|---|---|---|---|---|---|
| semua | Dashboard | `/admin/dashboard` | kartu KPI, banner SLA | none | n/a | `surface`, `line`, `Badge` | sm, lg |
| semua | Pembeli | `/admin/buyers`, `/admin/buyers/[id]` | cari, daftar, detail | tombol aksi untuk SUPPORT_VIEWER; Reset strike selain SUPER | halaman "Akses ditolak" 403 | `Table`, `Modal`, `danger` | sm, lg |
| SUPER | Pengaturan | `/admin/settings` | form per key, riwayat, Rollback | menu untuk non-SUPER | 403 | `Input`, `ReauthModal` | lg |
| SUPER | Admin | `/admin/admins` | buat, nonaktifkan, reset 2FA | non-SUPER | 403 | `Table`, `ConfirmDialog` | lg |
| SUPER | Audit | `/admin/audit` | filter, ekspor CSV | non-SUPER | 403 | `Table` | lg |
| SUPER, OPS | Laporan | `/admin/reports` | tombol unduh 3 CSV | MEDIATOR, SUPPORT | 403 | `Button` | lg |
| SUPER, OPS | Pengumuman | `/admin/announcements` | CRUD banner | MEDIATOR, SUPPORT | 403 | `Modal`, `Badge` | lg |

### Browser journey
1. SUPER_ADMIN login (fixture `storageState`) buka `/admin/dashboard`, harus melihat kartu "Pesanan hari ini", "Sengketa terbuka".
2. SUPPORT_VIEWER buka `/admin/buyers`, melihat daftar tetapi tidak ada tombol Suspend; buka `/admin/settings` langsung, harus melihat "Anda tidak memiliki izin untuk tindakan ini."
3. OPS_ADMIN membuka detail pembeli, Suspend tanpa alasan: pesan validasi; dengan alasan: badge "Ditangguhkan" dan baris di audit (dicek via request sebagai SUPER).
4. SUPER_ADMIN ubah `radius_global_max_m`, modal re-auth minta kode TOTP, setelah benar nilai tersimpan dan muncul di Riwayat; klik Rollback mengembalikan.
5. SUPER_ADMIN buat admin OPS, nonaktifkan; coba nonaktifkan dirinya sebagai satu-satunya SUPER: pesan penolakan.
6. OPS_ADMIN unduh `orders.csv`; buat pengumuman; `GET /public/announcements` memuatnya.

### E2E scenarios
| Id | Type | Platform | Role | Page / screen | Steps | Expected (what the user sees) | API/DB state | Data |
|---|---|---|---|---|---|---|---|---|
| admin-console-C01 | common | web | SUPER | `/admin/dashboard` | buka | kartu KPI terisi | summary 200 | order seed |
| admin-console-C02 | common | web | SUPER | semua menu | iterasi 13 menu | semua terbuka | n/a | admin SUPER |
| admin-console-C03 | common | web | OPS | `/admin/buyers/[id]` | suspend + alasan | badge "Ditangguhkan" | status SUSPENDED, audit 1 baris | pembeli |
| admin-console-C04 | common | web | SUPER | `/admin/settings` | ubah dalam rentang + TOTP | nilai baru tampil | history +1, cache invalid | setting |
| admin-console-C05 | common | web | SUPER | `/admin/settings` | rollback | nilai lama kembali | history +1 | setting |
| admin-console-C06 | common | web | SUPER | `/admin/admins` | buat OPS, nonaktifkan | baris berstatus nonaktif | users ADMIN | email unik |
| admin-console-C07 | common | web | SUPER | `/admin/audit` | filter + ekspor | file CSV terunduh | read-only | audit seed |
| admin-console-C08 | common | web | OPS | `/admin/reports` | unduh orders.csv | file terunduh | n/a | order seed |
| admin-console-C09 | common | web | OPS | `/admin/announcements` | buat | muncul di daftar | public endpoint memuat | judul unik |
| admin-console-C10 | common | web | SUPER | menu Pesanan, Toko, Sengketa, Log WA, Flag fraud, Ulasan, Template WA, Kategori | klik satu per satu | URL dan judul halaman sesuai | n/a | admin SUPER |
| admin-console-C11 | common | web | SUPPORT | `/admin/fraud-flags` | buka | baris flag OPEN dengan jenis, subjek, detail, status | seed `fraud_flags` | flag uji |
| admin-console-N01 | negative | web | OPS | detail pembeli | suspend tanpa alasan | pesan "Input tidak valid." | status tetap | pembeli |
| admin-console-N02 | negative | web | SUPER | settings | nilai di luar rentang §4.0 | pesan validasi | tidak berubah | setting |
| admin-console-N03 | negative | api | SUPER | PUT settings | tanpa `X-Reauth-Token` | 401 `REAUTH_REQUIRED` | tidak berubah | setting |
| admin-console-N04 | negative | web | SUPER | modal re-auth | TOTP salah | "Kode verifikasi salah." | tidak berubah | setting |
| admin-console-N05 | negative | web | SUPER | `/admin/admins` | email duplikat | "Data sudah ada." | tidak berubah | email |
| admin-console-N06 | negative | web | OPS | pengumuman | `ends_at` < `starts_at` | pesan validasi | tidak ada baris | tanggal |
| admin-console-E01 | edge | web | SUPPORT | `/admin/buyers` | cari nama tak ada | state kosong | n/a | kata unik |
| admin-console-E02 | edge | api | SUPER | deactivate admin | satu-satunya SUPER | 409 `LAST_SUPER_ADMIN` | tetap aktif | 1 SUPER |
| admin-console-E03 | edge | api | SUPER | rollback | key tanpa riwayat | 404 `NOT_FOUND` | n/a | key baru |
| admin-console-E04 | edge | api | OPS | orders.csv | nama pembeli `=…` | sel diawali `'` | n/a | nama berbahaya |
| admin-console-E05 | edge | api | SUPER | PUT settings ×2 | `expected_updated_at` basi | 409 `VERSION_CONFLICT` | satu perubahan | setting |
| admin-console-M01 | mischief | web | SUPPORT | semua menu | iterasi + URL langsung | hanya yang diizinkan terlihat; sisanya 403 | tidak berubah | admin SUPPORT |
| admin-console-M02 | mischief | web | OPS | semua menu | idem | idem | tidak berubah | admin OPS |
| admin-console-M03 | mischief | web | MEDIATOR | semua menu | idem | idem | tidak berubah | admin MEDIATOR |
| admin-console-M04 | mischief | api | SUPPORT | POST suspend | langsung via API | 403 `FORBIDDEN_ROLE` | status tetap | pembeli |
| admin-console-M05 | mischief | api | BUYER token | GET summary | Bearer pembeli | 403 `AUDIENCE_MISMATCH` | n/a | token buyer |
| admin-console-M06 | mischief | api | SUPER | PUT settings | tanpa CSRF | 403 `CSRF_INVALID` | tidak berubah | setting |

Test file per id: `e2e/tests/admin-console/<id>.spec.ts`.

### Open questions
None.
