# Deploy penjual (web + API) satu host

Persiapan 9.1 seller-landing-dashboard. Deploy hanya atas "GO" pemilik; dokumen ini tidak men-deploy apa pun.

## Prasyarat (pemilik)
- Server Linux dengan Docker + Compose plugin, port 80/443 terbuka; domain mengarah ke IP server (TLS otomatis oleh Caddy).
- Object storage S3 (R2/S3) dengan bucket dan CORS dari `infra/s3-cors.json`.
- `infra/prod/.env` dari `infra/prod/.env.example`, semua terisi nilai produksi (jangan di-commit; sudah di-ignore).
- Keputusan terbuka yang memblokir `scripts/check-golive.sh`: template WhatsApp APPROVED Meta, `integrity_mode=REAL` (butuh Play Integrity, bentrok dengan A65), `dpo_contact` dan versi hukum final.

## Urutan deploy
1. `git checkout <tag/commit rilis>` di server.
2. `docker compose -f infra/prod/docker-compose.yml --env-file infra/prod/.env up -d postgres redis`
3. Cadangkan DB **sebelum** migrasi: `docker compose ... exec postgres pg_dump -U $POSTGRES_USER -Fc $POSTGRES_DB > backup-$(date +%F-%H%M).dump`
4. Migrasi (forward-only): `sqlx migrate run --source backend/migrations` dengan `DATABASE_URL` menunjuk ke Postgres (port tidak dipublikasikan; jalankan dari kontainer sementara/tunnel).
5. `docker compose ... up -d --build api web caddy`
6. SUPER_ADMIN pertama: `docker compose ... run --rm api admin:create --email <email>` (sandi dari env `ADMIN_PASSWORD`).
7. Isi pengaturan lewat CLI resmi: `api settings:set --key dpo_contact --value '"..."' --by <email-admin>`.
8. `bash scripts/check-golive.sh` (env prod dimuat) lalu `bash scripts/smoke-deploy.sh https://<domain>`.
9. Tutup dengan butir manual: login penjual nyata, dashboard tampil, notifikasi uji masuk.

## Rollback
| Kasus | Tindakan |
|---|---|
| Kode bermasalah, skema belum berubah | `git checkout <tag sebelumnya>` lalu `up -d --build api web`. |
| Kode bermasalah setelah migrasi | Migrasi forward-only (tanpa down). Perbaiki ke depan dengan migrasi baru, atau pulihkan dump langkah 3 (`pg_restore --clean`), dengan konsekuensi kehilangan data sejak backup. Putuskan bersama pemilik sebelum memulihkan. |
| Pengaturan salah | `docs/runbooks/settings-rollback.md`. |
| Web saja bermasalah | Build ulang `web` dari tag sebelumnya; API tidak terdampak. |

Migrasi harus kompatibel mundur satu rilis (`scripts/check-migration-compat.sh`), supaya kode lama tetap jalan di skema baru saat rollback kode.

## Setelah deploy
- Isi `API_BASE_URL` (https) dan `SPKI_PINS` (>= 2 pin; pin kunci yang stabil, bukan sertifikat yang berganti tiap pembaruan) sebagai variabel GitHub, lalu jalankan `release-seller-apk` (9.2).
- Pantau `docs/runbook.md` dan `docs/runbooks/`.
