#!/usr/bin/env bash
# Runbook wajib ada dan memuat unsur wajib (RUNBOOK-01, PRV-04): langkah, penanggung jawab, verifikasi.
# Runbook insiden data (PRV-04) juga memuat batas 3x24 jam. Pakai: check-runbooks.sh [ROOT]
set -euo pipefail
root="${1:-$(cd "$(dirname "$0")/.." && pwd)}"
fail=0
for name in wa-down db-failover settings-rollback mass-session-revoke data-incident; do
  f="$root/docs/runbooks/$name.md"
  [ -f "$f" ] || { echo "FAIL: $f tidak ada"; fail=1; continue; }
  for pat in '^## Langkah' '^## Penanggung jawab'; do
    grep -q -- "$pat" "$f" || { echo "FAIL: $f tidak memuat '$pat'"; fail=1; }
  done
  if [ "$name" = data-incident ]; then
    grep -q -- '3×24 jam' "$f" || { echo "FAIL: $f tidak memuat '3×24 jam'"; fail=1; }
  else
    grep -q -- '^## Verifikasi' "$f" || { echo "FAIL: $f tidak memuat '## Verifikasi'"; fail=1; }
  fi
done
[ "$fail" -eq 0 ] && echo "OK: 5 runbook lengkap (langkah, penanggung jawab, verifikasi)"
exit "$fail"
