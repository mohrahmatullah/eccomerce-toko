#!/usr/bin/env bash
# Kompatibilitas mundur migrasi (NFR-02, E07): biner versi lama harus tetap jalan pada skema baru (deploy bergulir).
# Aturan expand/contract: migrasi tidak boleh menghapus/mengganti nama/mengubah tipe kolom atau tabel, atau menambah
# kolom NOT NULL tanpa DEFAULT. Pengecualian sadar: tulis `-- compat:ok <alasan>` pada baris yang sama.
# Pakai: check-migration-compat.sh [BASE_REF]  (hanya migrasi yang berubah sejak BASE_REF; bawaan: semua)
set -euo pipefail
cd "$(dirname "$0")/../backend/migrations"
base="${1:-}"
if [ -n "$base" ] && git rev-parse --verify -q "$base" >/dev/null; then
  files="$(git diff --name-only --diff-filter=A "$base" -- . | xargs -r -n1 basename | sort)"
else
  files="$(ls *.sql | sort)"
fi
bad=0
for f in $files; do
  [ -f "$f" ] || continue
  while IFS= read -r hit; do
    echo "FAIL $f:$hit"; bad=1
  done < <(grep -nEi 'DROP[[:space:]]+(TABLE|COLUMN)|RENAME[[:space:]]+(TO|COLUMN)|ALTER[[:space:]]+COLUMN[[:space:]]+[a-z_]+[[:space:]]+(SET[[:space:]]+DATA[[:space:]]+)?TYPE|ADD[[:space:]]+COLUMN[^,;]*NOT[[:space:]]+NULL' "$f" | grep -vi 'compat:ok' | grep -viE 'DEFAULT|GENERATED' || true)
done
[ "$bad" = 0 ] && echo "migration-compat: OK ($(echo "$files" | wc -w) migrasi diperiksa)"
exit "$bad"
