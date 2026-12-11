# Runbook rollback pengaturan

Berlaku bila perubahan `system_settings` (mis. radius, batas COD, `maintenance_mode`) menimbulkan masalah.

## Penanggung jawab
| Peran | Tanggung jawab | Orang |
|---|---|---|
| SUPER_ADMIN | melakukan rollback lewat `/admin/settings` (re-auth) atau CLI | [VERIFY: pemilik mengisi] |
| On-call SRE | rollback lewat CLI bila konsol admin tidak tersedia | [VERIFY] |

## Langkah
1. Cari nilai lama di riwayat (append-only):
   ```sql
   SELECT changed_at, old_value, new_value, changed_by
   FROM system_settings_history WHERE key = 'maintenance_mode' ORDER BY changed_at DESC LIMIT 5;
   ```
2. Tulis ulang nilai lama lewat jalur resmi agar tervalidasi, tercatat, dan cache dihapus:
   - Konsol: `/admin/settings` (SUPER_ADMIN, re-auth), tombol rollback pada riwayat.
   - CLI: `api settings:set --key maintenance_mode --value false --by ops@contoh.id`.
3. Jangan `UPDATE system_settings` langsung: riwayat tidak tercatat dan cache `cfg:*` tetap lama (kedaluwarsa sendiri <= 66 dtk).
4. Pemeliharaan darurat: `maintenance_mode=true` mengembalikan 503 `MAINTENANCE` untuk semua rute kecuali `/healthz`, `/readyz`, `/public/config`.

## Verifikasi
- `GET /admin/settings` menampilkan nilai lama dan `updated_at` terbaru; satu baris baru di `system_settings_history`.
- Perilaku yang bermasalah pulih (uji satu permintaan yang terdampak) dan entri tercatat di `admin_audit_logs`.
