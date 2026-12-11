#!/usr/bin/env bash
# Gerbang keamanan rantai pasok (SEC-39): rahasia, cargo audit, cargo deny, npm audit, flutter pub outdated, SAST.
# Gagal pada advisory tinggi, crate/lisensi terlarang, rahasia, atau paket Dart discontinued.
# SKIP_FLUTTER=1 melewati pub outdated (host tanpa Flutter).
source "$(dirname "$0")/checks/lib.sh"
cd "$ROOT"
python3 scripts/scan_secrets.py
(cd backend && cargo deny check)
(cd backend && cargo audit)
(cd web && npm audit --audit-level=high)
npm audit --audit-level=high
# SAST: lint SQL konkatenasi (SEC-31), guard rute (SEC-32), clippy -D warnings dijalankan di job backend
python3 backend/scripts/sql_concat_lint.py backend
(cd backend && cargo run -q -p api -- lint:routes)
if [ "${SKIP_FLUTTER:-0}" != 1 ]; then
  command -v flutter >/dev/null || skip "flutter tidak ada (set SKIP_FLUTTER=1 untuk melewati)"
  for app in mobile-buyer mobile-seller; do
    out="$(cd "$app" && flutter pub outdated 2>&1)" || true
    echo "$out" | tail -4
    if grep -qi 'discontinued' <<<"$out"; then fail "$app memakai paket discontinued"; fi
  done
fi
ok "gerbang keamanan lolos"
