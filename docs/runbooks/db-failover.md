# Runbook failover database

Berlaku bila primer PostgreSQL 16 + PostGIS 3 tidak tersedia. Target pemulihan FRD §7.5: RPO <= 15 menit, RTO <= 2 jam.

## Penanggung jawab
| Peran | Tanggung jawab | Orang |
|---|---|---|
| On-call SRE | mempromosikan replika, mengarahkan `DATABASE_URL`, memulai ulang proses | [VERIFY: pemilik mengisi] |
| Owner produk | menyetujui `maintenance_mode` dan komunikasi ke pengguna | [VERIFY] |

## Gejala
`/readyz` 503 `SERVICE_UNAVAILABLE` sementara `/healthz` tetap 200; log `koneksi database gagal`; alert 5xx.

## Langkah
1. Konfirmasi primer benar-benar mati (bukan jaringan). Aktifkan `maintenance_mode` bila perlu (`api settings:set`, lihat rollback pengaturan) dan hentikan penulisan.
2. Promosikan replika. Pastikan ekstensi `postgis`, `pgcrypto`, `citext`, `btree_gist` ada.
3. Arahkan `DATABASE_URL` (secret/env) ke primer baru lalu mulai ulang `api` dan `worker`.
4. Jangan menjalankan migrasi baru saat failover; migrasi hanya maju (forward-only).
5. Redis bukan sumber kebenaran: bila ikut hilang, sistem turun ke DB, sedangkan limit OTP/PIN/login ditolak (fail-closed) sampai Redis pulih.
6. Bila replika tertinggal (RPO terlampaui), catat jendela data hilang dan beri tahu owner; order yang hilang tidak dibuat ulang otomatis.

## Verifikasi
- `GET /readyz` 200 dan jumlah migrasi terapan = head (`sqlx migrate info`).
- `SELECT count(*) FROM jobs WHERE status='RUNNING'`: job `RUNNING` > 5 menit dikembalikan ke `PENDING` oleh runner (tunggu satu putaran).
- Alert 5xx padam; satu order uji (staging) dapat dibuat. Jalankan `scripts/restore-drill.sh` secara berkala untuk membuktikan backup dapat dipulihkan.
