#!/usr/bin/env bash
# hardening-release-C01: pohon bersih -> semua job keamanan hijau.
source "$(dirname "$0")/lib.sh"
SKIP_FLUTTER="${SKIP_FLUTTER:-0}" bash "$ROOT/scripts/check-security.sh"
ok "C01 gerbang keamanan hijau pada pohon bersih"
