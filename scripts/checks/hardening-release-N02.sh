#!/usr/bin/env bash
# hardening-release-N02: cargo deny terhadap manifest uji dengan crate terlarang (openssl) harus gagal.
source "$(dirname "$0")/lib.sh"
command -v cargo-deny >/dev/null || skip "cargo-deny belum terpasang"
work="$(mktemp -d)"; trap 'rm -rf "$work"' EXIT
cp -r "$ROOT/tools/fixtures/bad-deps/." "$work/"
cp "$ROOT/backend/deny.toml" "$work/deny.toml"      # konfigurasi nyata proyek, bukan salinan terpisah
(cd "$work" && expect_fail cargo deny check bans) || fail "cargo deny meloloskan crate terlarang"
ok "N02 cargo deny menolak crate terlarang (openssl)"
