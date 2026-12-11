#!/usr/bin/env bash
# hardening-release-C02 (DOD-02): migrasi bersih dua kali pada PostgreSQL 16 + PostGIS kosong; skema proses kedua
# identik dengan yang pertama; migrasi ulang tidak mengubah apa pun; `cargo sqlx prepare --check` lolos.
source "$(dirname "$0")/lib.sh"
command -v sqlx >/dev/null || skip "sqlx-cli belum terpasang"
a="hr_c02_a_$$"; b="hr_c02_b_$$"
base="${PG_ADMIN_URL%/*}"
cleanup() { psql "$PG_ADMIN_URL" -qc "DROP DATABASE IF EXISTS $a WITH (FORCE)" -c "DROP DATABASE IF EXISTS $b WITH (FORCE)" >/dev/null 2>&1 || true; }
trap cleanup EXIT
for db in "$a" "$b"; do
  psql "$PG_ADMIN_URL" -qc "CREATE DATABASE $db"
  sqlx migrate run --source "$ROOT/backend/migrations" --database-url "$base/$db" >/dev/null
done
# migrasi ulang pada DB yang sudah termigrasi: tanpa pekerjaan baru
again="$(sqlx migrate run --source "$ROOT/backend/migrations" --database-url "$base/$a" 2>&1)"
grep -qi 'applied' <<<"$again" && fail "migrasi ulang menerapkan sesuatu: $again"
dump() { pg_dump --schema-only --no-owner --no-privileges "$base/$1" | grep -vE '^(--|SET |SELECT pg_catalog.set_config|.restrict |.unrestrict )' ; }
diff <(dump "$a") <(dump "$b") >/dev/null || fail "skema dua kali migrasi berbeda"
sqlx migrate info --source "$ROOT/backend/migrations" --database-url "$base/$a" 2>&1 | grep -qi 'pending' && fail "ada migrasi pending"
(cd "$ROOT/backend" && DATABASE_URL="$base/$a" cargo sqlx prepare --check --workspace >/dev/null)
ok "C02 migrasi bersih 2x, skema identik, tanpa migrasi pending, sqlx prepare --check"
