#!/usr/bin/env bash
# hardening-release-E10: backup uji dipulihkan ke DB kosong; jumlah baris tabel kunci sama.
source "$(dirname "$0")/lib.sh"
command -v pg_dump >/dev/null || skip "pg_dump tidak ada"
src="hr_e10_src_$$"
trap 'psql "$PG_ADMIN_URL" -qc "DROP DATABASE IF EXISTS $src WITH (FORCE)" >/dev/null 2>&1 || true' EXIT
psql "$PG_ADMIN_URL" -qc "CREATE DATABASE $src"
sqlx migrate run --source "$ROOT/backend/migrations" --database-url "${PG_ADMIN_URL%/*}/$src" >/dev/null
# data uji: setting + pengguna + admin audit agar bukan tabel kosong semua
psql "${PG_ADMIN_URL%/*}/$src" -qc "INSERT INTO users (id, role, phone_e164, password_hash, full_name) VALUES (gen_random_uuid(), 'BUYER', '+6281299900001', 'argon2id\$x', 'Pembeli Drill')"
bash "$ROOT/scripts/restore-drill.sh" "${PG_ADMIN_URL%/*}/$src"
ok "E10 pemulihan ke DB kosong: jumlah baris tabel kunci sama"
