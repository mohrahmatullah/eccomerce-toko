# Konsol admin (admin-console)

## Matriks izin (`backend/crates/domain/src/permissions.rs`, satu-satunya tabel)
| Izin | SUPER | OPS | MEDIATOR | SUPPORT | Dipakai oleh |
|---|---|---|---|---|---|
| `ViewOrders` | ya | ya | ya | ya | dasbor, daftar/detail pembeli, pesanan |
| `ManageUsers` | ya | ya | ya | tidak | suspend, aktifkan, blacklist, blokir perangkat |
| `ResetStrikes` | ya | tidak | tidak | tidak | reset strike |
| `SettingsWrite` | ya | tidak | tidak | tidak | pengaturan, riwayat, rollback |
| `ManageAdmins` | ya | tidak | tidak | tidak | akun admin |
| `ViewAuditLog` | ya | tidak | tidak | tidak | audit log dan ekspor |
| `ManageAnnouncements` | ya | ya | tidak | tidak | pengumuman |
| `ExportReports` | ya | ya | tidak | tidak | laporan CSV |

Menu web (`web/src/lib/nav.ts`) mengikuti matriks ini; peran tanpa izin tidak melihat entrinya dan membuka URL langsung menghasilkan 403 di layar. API tetap menolak sendiri (`FORBIDDEN_ROLE`).

## Autentikasi aksi sensitif
Memakai mekanisme yang ada: `POST /auth/admin/reauth {password}` membuka jendela `admin_reauth_window_sec`. Aksi yang meminta re-auth (ubah/rollback setting, buat/ubah/nonaktifkan admin, reset 2FA) menjawab 401 `UNAUTHENTICATED` bila jendela habis; web membuka modal password lalu mengulang aksi. CSRF (`X-CSRF-Token`) diperiksa di extractor `AuthAdmin`.

## Endpoint
- `GET /admin/dashboard/summary`
- `GET /admin/buyers`, `GET /admin/buyers/{id}`; `POST /admin/users/{id}/suspend|activate`; `POST /admin/users/{id}/devices/{device_id}/block`; blacklist dan reset strike dari fraud-reputation
- `GET /admin/settings`, `PUT /admin/settings/{key}`, `GET /admin/settings/{key}/history`, `POST /admin/settings/{key}/rollback`
- `GET|POST /admin/admins`, `PUT /admin/admins/{id}`, `POST /admin/admins/{id}/deactivate|reset-2fa`
- `GET /admin/audit-logs` (`format=csv` untuk ekspor)
- `GET|POST /admin/announcements`, `PUT|DELETE /admin/announcements/{id}`; publik `GET /public/announcements?audience=BUYER|SELLER`
- `GET /admin/reports/{orders,stores,cancellations}.csv`

Setiap aksi tulis menulis `admin_audit_logs` pada transaksi yang sama; perubahan setting juga menulis `system_settings_history`. CSV menetralkan sel berawalan `= + - @ TAB CR` dengan `'`.
