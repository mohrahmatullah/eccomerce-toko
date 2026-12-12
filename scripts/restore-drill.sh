#!/usr/bin/env bash
# Latihan pemulihan (E10, NFR-04): dump basis data sumber, pulihkan ke basis data kosong, bandingkan jumlah baris
# tabel kunci. Pakai: restore-drill.sh [SOURCE_DATABASE_URL]. Sumber bawaan: DATABASE_URL.
# Verifikasi lapangan (backup produksi, RPO <= 15 mnt, RTO <= 2 jam) tetap NEEDS-HUMAN.
set -euo pipefail
SRC="${1:-${DATABASE_URL:-postgres://daridanke:daridanke@localhost:5433/daridanke}}"
ADMIN="${PG_ADMIN_URL:-${SRC%/*}/postgres}"
DST_NAME="restore_drill_$$"
DST="${SRC%/*}/$DST_NAME"
dump="$(mktemp)"
cleanup() { rm -f "$dump"; psql "$ADMIN" -qc "DROP DATABASE IF EXISTS $DST_NAME WITH (FORCE)" >/dev/null 2>&1 || true; }
trap cleanup EXIT
# Format teks: `SET transaction_timeout` (klien pg_dump lebih baru dari server) dibuang; galat lain menggagalkan restore.
pg_dump --no-owner --no-privileges --file "$dump" "$SRC"
psql "$ADMIN" -qc "CREATE DATABASE $DST_NAME"
grep -v '^SET transaction_timeout' "$dump" | psql -q -v ON_ERROR_STOP=1 "$DST" >/dev/null
tables=(users orders order_items order_status_history stores products system_settings admin_audit_logs jobs notification_outbox)
bad=0
for t in "${tables[@]}"; do
  a="$(psql "$SRC" -Atc "SELECT count(*) FROM $t")"
  b="$(psql "$DST" -Atc "SELECT count(*) FROM $t")"
  if [ "$a" = "$b" ]; then echo "OK $t $a"; else echo "FAIL $t sumber=$a pulih=$b"; bad=1; fi
done
[ "$bad" = 0 ] && echo "restore-drill: OK (${#tables[@]} tabel kunci sama)"
exit "$bad"
