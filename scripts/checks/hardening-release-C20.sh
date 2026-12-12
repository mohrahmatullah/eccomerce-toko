#!/usr/bin/env bash
# hardening-release-C20: keempat runbook (+ insiden data) ada dan memuat langkah, pemilik, verifikasi; negatif: berkas hilang -> gagal.
source "$(dirname "$0")/lib.sh"
bash "$ROOT/scripts/check-runbooks.sh"
work="$(mktemp -d)"; trap 'rm -rf "$work"' EXIT
cp -r "$ROOT/docs" "$work/docs"; rm "$work/docs/runbooks/db-failover.md"
expect_fail bash "$ROOT/scripts/check-runbooks.sh" "$work" || fail "pemeriksaan meloloskan runbook yang hilang"
ok "C20 runbook lengkap; berkas hilang terdeteksi"
