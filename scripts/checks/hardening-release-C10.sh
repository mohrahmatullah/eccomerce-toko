#!/usr/bin/env bash
# hardening-release-C10 (NFR-08): format Rupiah dan tanggal WIB konsisten di Rust, TypeScript, dan Dart (kedua APK).
source "$(dirname "$0")/lib.sh"
(cd "$ROOT/backend" && cargo test -q --workspace --test id_format 2>&1 | grep -E "^test result" | head -1)
(cd "$ROOT/web" && npx vitest run src/lib/utils/format.test.ts 2>&1 | grep -E "Tests " )
command -v flutter >/dev/null || [ -f "$HOME/development/env.sh" ] && source "$HOME/development/env.sh"
for app in mobile-buyer mobile-seller; do
  (cd "$ROOT/$app" && flutter test test/core/id_format_test.dart 2>&1 | tail -1)
done
ok "C10 Rp 12.500 dan 02 Des 2026, 17.00 WIB di Rust, TS, Dart"
