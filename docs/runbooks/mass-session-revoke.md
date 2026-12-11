# Runbook pencabutan sesi massal

Berlaku bila kunci penandatangan JWT/cookie diduga bocor, atau insiden akun massal. Dampak: **semua** pengguna (pembeli, penjual, admin) harus login ulang.

## Penanggung jawab
| Peran | Tanggung jawab | Orang |
|---|---|---|
| On-call SRE | menjalankan CLI di host dengan akses `DATABASE_URL` | [VERIFY: pemilik mengisi] |
| Owner produk | menyetujui dampak (semua pengguna keluar) | [VERIFY] |

## Langkah
1. Bila kunci bocor: rotasi dulu `JWT_SIGNING_KEYS` dan `JWT_CURRENT_KID` (kid lama dihapus dari daftar), lalu mulai ulang proses.
2. Jalankan CLI (tercatat di riwayat setting bila `--by` diberikan):
   ```bash
   DATABASE_URL=... api sessions:revoke-all --by ops@contoh.id
   ```
   CLI mencabut semua `refresh_tokens` (termasuk cookie sesi admin) dan menaikkan setting `auth_min_iat` ke waktu sekarang; ambang tidak pernah turun, jadi aman diulang.
3. Satu akun saja: cabut dari `/admin/buyers/{id}` (suspend/blokir mencabut sesi) atau, untuk penjual, hentikan sesinya lewat daftar sesi akun.
4. Admin harus login ulang lewat `/admin/login`; bila tidak ada admin yang bisa masuk, buat SUPER_ADMIN dengan `api admin:create`.

## Verifikasi
- Access token lama ditolak `401 TOKEN_EXPIRED` ("Sesi telah berakhir. Silakan masuk kembali.") dan refresh lama ditolak.
- `SELECT count(*) FROM refresh_tokens WHERE revoked_at IS NULL` = 0 tepat setelah perintah; login baru berhasil dan token barunya diterima.
- `SELECT value FROM system_settings WHERE key='auth_min_iat'` = epoch yang dijalankan.
