#!/usr/bin/env bash
# hardening-release-E10: backup uji dipulihkan ke DB kosong; jumlah baris tabel kunci sama.
source "$(dirname "$0")/lib.sh"
command -v pg_dump >/dev/null || skip "pg_dump tidak ada"
src="hr_e10_src_$$"
trap 'psql "$PG_ADMIN_URL" -qc "DROP DATABASE IF EXISTS $src WITH (FORCE)" >/dev/null 2>&1 || true' EXIT
psql "$PG_ADMIN_URL" -qc "CREATE DATABASE $src"
sqlx migrate run --source "$ROOT/backend/migrations" --database-url "${PG_ADMIN_URL%/*}/$src" >/dev/null
# data uji: fixture backup (users + stores) agar bukan tabel kosong semua
psql -v ON_ERROR_STOP=1 "${PG_ADMIN_URL%/*}/$src" -qf "$ROOT/tools/fixtures/backup/restore_seed.sql"
[ "$(psql "${PG_ADMIN_URL%/*}/$src" -Atc "SELECT count(*) FROM stores")" = 1 ] || fail "fixture backup tidak termuat"
bash "$ROOT/scripts/restore-drill.sh" "${PG_ADMIN_URL%/*}/$src"
ok "E10 pemulihan ke DB kosong: jumlah baris tabel kunci sama"
