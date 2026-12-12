#!/usr/bin/env bash
# hardening-release-C14 (DOD-09): traceability lengkap, tanpa baris 'planned'; baris 'planned' sintetis harus ditolak.
source "$(dirname "$0")/lib.sh"
bash "$ROOT/scripts/check-traceability.sh" || fail "traceability nyata gagal"
tmp="$(mktemp)"; trap 'rm -f "$tmp"' EXIT
sed '0,/| done (belum deploy) |$/s//| planned |/' "$ROOT/openspec/frd-traceability.md" > "$tmp"
expect_fail bash "$ROOT/scripts/check-traceability.sh" "$tmp" || fail "baris planned sintetis lolos"
ok "C14 traceability lulus dan baris planned ditolak"
