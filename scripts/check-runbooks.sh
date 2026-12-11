#!/usr/bin/env bash
# Memastikan runbook insiden data ada dan memuat unsur wajib (PRV-04): langkah, penanggung jawab, batas 3x24 jam.
set -euo pipefail
cd "$(dirname "$0")/.."
f=docs/runbooks/data-incident.md
[ -f "$f" ] || { echo "FAIL: $f tidak ada"; exit 1; }
fail=0
for pat in '^## Langkah' '^## Penanggung jawab' '3×24 jam'; do
  grep -q -- "$pat" "$f" || { echo "FAIL: $f tidak memuat '$pat'"; fail=1; }
done
[ "$fail" -eq 0 ] && echo "OK: $f lengkap"
exit "$fail"
