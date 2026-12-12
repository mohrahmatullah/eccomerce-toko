#!/usr/bin/env bash
# hardening-release-C16 (DOD-10): inventaris jenis uji lengkap; direktori kosong ditolak.
source "$(dirname "$0")/lib.sh"
bash "$ROOT/scripts/check-test-inventory.sh" "$ROOT" >/dev/null || fail "inventaris nyata gagal"
empty="$(mktemp -d)"; trap 'rm -rf "$empty"' EXIT
expect_fail bash "$ROOT/scripts/check-test-inventory.sh" "$empty" || fail "repo kosong lolos inventaris"
ok "C16 inventaris uji lengkap dan repo kosong ditolak"
