#!/usr/bin/env bash
# hardening-release-E07: migrasi kompatibel mundur (guard expand/contract); lalu suite lama pada skema baru bila BASE_REF diberikan.
source "$(dirname "$0")/lib.sh"
bash "$ROOT/scripts/check-migration-compat.sh" "${BASE_REF:-}"
# Negatif: migrasi yang menjatuhkan kolom harus terdeteksi.
work="$(mktemp -d)"; trap 'rm -rf "$work"' EXIT
mkdir -p "$work/backend/migrations" "$work/scripts"
cp "$ROOT/scripts/check-migration-compat.sh" "$work/scripts/"
echo 'ALTER TABLE users DROP COLUMN full_name;' > "$work/backend/migrations/9999_bad.sql"
expect_fail bash "$work/scripts/check-migration-compat.sh" || fail "guard meloloskan DROP COLUMN"
ok "E07 migrasi kompatibel mundur; DROP COLUMN terdeteksi (guard statis; suite biner lama = NEEDS-HUMAN/CI)"
