# Runbook operasional DariDanKe

Berlaku untuk backend `platform-foundation`. Semua perintah dijalankan dari root repo oleh operator. Pesan dan kode galat mengikuti `openspec/changes/platform-foundation/design.md`.

## 0. Prasyarat dan konfigurasi

Konfigurasi 12-factor dari lingkungan (`backend/.env.example`). Rahasia tidak punya nilai bawaan: proses berhenti dan menyebut nama variabel bila `DATABASE_URL` atau `PASSWORD_PEPPER` hilang.

| Variabel | Wajib | Keterangan |
|---|---|---|
| `DATABASE_URL` | ya | Terhubung sebagai role `daridanke_app` (lihat §1), bukan pemilik skema |
| `PASSWORD_PEPPER` | ya | Pepper argon2id dan hash kunci Redis berisi data pribadi. Mengubahnya membatalkan semua hash lama |
| `REDIS_URL` | tidak | Tanpa Redis: degradasi ke database; limit kritis fail-closed |
| `BIND_ADDR` | tidak | Bawaan `0.0.0.0:8080` |
| `TRUST_PROXY` | tidak | `true` hanya di belakang proxy tepercaya (memakai `X-Forwarded-For`) |
| `CORS_ALLOWED_ORIGINS` | tidak | Origin web, dipisah koma; kosong = tidak ada CORS lintas-origin |
| `METRICS_BASIC_AUTH` | tidak | `user:password`; kosong = `/metrics` selalu 401 |
| `ENABLE_TEST_ROUTES` | tidak | **Jangan pernah `true` di produksi** (rute `/api/v1/_test/*`) |

Web (adapter-node, `infra/prod/docker-compose.yml`): `ADDRESS_HEADER=x-forwarded-for` dan `XFF_DEPTH=1` (jumlah proxy tepercaya di depan web; Caddy menimpa XFF masuk dengan IP klien). Proxy web `/api/*` TIDAK meneruskan `X-Forwarded-For` kiriman klien; IP selalu dari `getClientAddress()`, jadi tanpa `ADDRESS_HEADER` semua klien terlihat sebagai IP proxy (limit per-IP berbagi satu bucket), dan bila `ADDRESS_HEADER` diset tetapi header tidak ada (akses langsung tanpa proxy) permintaan `/api/*` gagal 500 (fail-closed, log menyebut sebabnya). Jangan membuka port web langsung ke internet.

Mode proses: `api --mode api` (HTTP), `--mode worker` (runner job tiap 5 dtk), `--mode all` (keduanya). Henti bersih dengan SIGTERM/Ctrl-C.

Stack lokal: `docker compose -f infra/docker-compose.yml up -d`, lalu `sqlx migrate run --source backend/migrations`, lalu `cargo run -p api -- --mode all`. `/readyz` harus 200.

## 1. Role database `daridanke_app`

Migrasi `0009` membuat role `daridanke_app` **tanpa LOGIN dan tanpa password**. Aplikasi wajib memakai role ini (atau anggotanya): hanya DML, tanpa DDL/TRUNCATE, dan tanpa UPDATE/DELETE pada `admin_audit_logs`, `order_status_history`, `system_settings_history`. Menjalankan aplikasi sebagai pemilik skema/superuser meniadakan proteksi append-only.

Aktivasi (sekali per lingkungan, oleh operator; password dari secret manager, jangan dari repo):

```sql
ALTER ROLE daridanke_app LOGIN PASSWORD '<dari-secret-manager>';
```

Migrasi dijalankan oleh role pemilik terpisah (`sqlx migrate run`), tidak oleh aplikasi. Rotasi password: `ALTER ROLE ... PASSWORD`, perbarui secret, mulai ulang proses.

## 2. Admin pertama

```bash
ADMIN_PASSWORD='<kata-sandi-kuat>' api admin:create --email ops@contoh.id --name "Super Admin"
```
Tanpa `ADMIN_PASSWORD` perintah meminta password tanpa echo. Duplikat email → `ALREADY_EXISTS`. Tidak ada rute HTTP untuk ini.

## 3. WhatsApp down

> Pengirim WhatsApp dimiliki change `notifications-worker`; bagian ini berlaku setelah change itu aktif.

1. Gejala: `notification_outbox` menumpuk (`PENDING`/gagal), alert dead-letter job naik.
2. Pesanan **tidak terblokir**: WhatsApp hanya notifikasi, aksi bisnis lewat aplikasi (SYS-02). Pastikan FCM (push) tetap jalan.
3. Periksa status penyedia; jangan mengirim ulang manual dengan menyalin PIN/nomor (tidak boleh lewat WhatsApp).
4. Setelah pulih, job antrean berjalan sendiri (retry eksponensial maksimal 8 kali, lalu `FAILED`). Job `FAILED` yang masih relevan: ubah `status='PENDING'`, `attempts=0`, `run_at=now()` pada baris `jobs` terkait.
5. Pesan kedaluwarsa tidak dikirim ulang bila sudah tidak relevan.

## 4. Failover database

1. Gejala: `/readyz` 503 (`SERVICE_UNAVAILABLE`) sementara `/healthz` tetap 200; log `koneksi database gagal`.
2. Promosikan replika (PostgreSQL 16 + PostGIS 3). Pastikan ekstensi `postgis`, `pgcrypto`, `citext`, `btree_gist` ada.
3. Arahkan `DATABASE_URL` ke primer baru dan mulai ulang `api`/`worker`.
4. Verifikasi: `/readyz` 200 (jumlah migrasi = head), `SELECT count(*) FROM jobs WHERE status='RUNNING'` — job `RUNNING` > 5 menit otomatis dikembalikan ke `PENDING` oleh runner.
5. Redis bukan sumber kebenaran: kehilangan Redis hanya menurunkan performa; limit OTP/PIN/login ditolak (fail-closed) sampai Redis pulih.
6. Setelah failover, jalankan `cargo sqlx prepare --check --workspace` pada pipeline berikutnya.

## 5. Rollback pengaturan

Setiap perubahan setting tercatat di `system_settings_history` (key, nilai lama, nilai baru, siapa, kapan; append-only).

```sql
SELECT changed_at, old_value, new_value, changed_by
FROM system_settings_history WHERE key = 'maintenance_mode' ORDER BY changed_at DESC LIMIT 5;
```
Rollback = tulis ulang nilai lama lewat jalur resmi agar tervalidasi, tercatat, dan cache dihapus:
```bash
api settings:set --key maintenance_mode --value false --by ops@contoh.id
```
Jangan `UPDATE system_settings` langsung: riwayat tidak tercatat dan cache `cfg:*` tetap lama (kedaluwarsa sendiri ≤ 66 dtk). Pemeliharaan darurat: `maintenance_mode=true` mengembalikan `503 MAINTENANCE` + `Retry-After` untuk semua rute kecuali `/healthz`, `/readyz`, `/public/config`.

## 6. Pencabutan sesi massal

Lihat `docs/runbooks/mass-session-revoke.md`: `api sessions:revoke-all [--by email]` mencabut semua refresh token dan menaikkan `auth_min_iat`; access token lama ditolak `401 TOKEN_EXPIRED`.
Runbook lain: `docs/runbooks/wa-down.md`, `db-failover.md`, `settings-rollback.md`, `data-incident.md`.

## 7. Housekeeping

Job harian (dedupe per tanggal): `PURGE_EXPIRED_OTP`, `PURGE_EXPIRED_TOKENS`, `ARCHIVE_LOGS` (`gps_integrity_events` > 12 bulan **dihapus**; belum ada penyimpanan arsip di v1). Bukti sengketa (retensi 24 bulan) tidak disentuh job ini. `PURGE_ORPHAN_MEDIA` dan backup harian menjadi tanggung jawab `media-upload-pipeline` dan infrastruktur (pg_dump/snapshot terjadwal di luar repo ini).

## 8. Anggaran kinerja

`bash infra/k6/run.sh` menyemai 5.000 toko dan memeriksa p95 discovery ≤ 300 ms serta endpoint lain ≤ 200 ms (FRD §7.5). CI menjalankannya terjadwal.

## Notifikasi dan job (notifications-worker)

Variabel lingkungan baru ada di `backend/.env.example` (bagian *notifications-worker*): `APP_URL`, `WA_*`, `FCM_*`, `VAPID_*`, `E2E_TEST_HOOKS`. Kanal tanpa kredensial dianggap belum dikonfigurasi: barisnya `FAILED` dengan `CHANNEL_NOT_CONFIGURED`, bukan hilang diam-diam. `E2E_TEST_HOOKS` **tidak boleh** aktif di produksi (server menolak start bila `APP_ENV=prod`).

- **Worker**: tiap 5 detik menjalankan runner job (retry 8x, backoff 5 dtk berlipat maksimal 1 jam, lalu dead-letter `FAILED`) dan pengirim outbox (WA, FCM, Web Push).
- **Timer order**: pengingat penjual di 30% dan 70% `seller_response_timeout_sec`, batal otomatis di 100%. Pengecualian adil: bila semua notifikasi pesanan baru gagal karena platform dan penjual terlihat dalam `seller_notify_last_seen_sec`, batas diperpanjang sekali `seller_notify_extension_sec`; bila tetap tidak ada respons, pesanan dibatalkan `PLATFORM_NOTIFY_FAILURE` tanpa strike.
- **Metrik** (`/metrics`): `job_lag_seconds`, `job_failed_total`, `outbox_queue_depth`, `wa_failure_ratio`, `platform_notify_failure_total`. Alert yang disarankan: `job_lag_seconds > 60`, `job_failed_total` naik, `wa_failure_ratio >= 0.5`.
- **Admin**: `/admin/notifications` (log tersamar, filter, retry untuk OPS/SUPER) dan `/admin/wa-templates` (ubah, uji kirim, tercatat di `admin_audit_logs`).
- **WhatsApp mati**: lihat `docs/runbooks/wa-down.md`.
