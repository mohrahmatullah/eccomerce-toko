#!/usr/bin/env bash
# hardening-release-E03 (DOD-03): state machine eksaustif; domain dan trigger DB sepakat pada 169 pasangan (T1-T21).
source "$(dirname "$0")/lib.sh"
cd "$ROOT/backend"
cargo test -q --workspace --test state_machine_props --test foundation_order_trigger 2>&1 | grep -E "^test result|FAILED"
ok "E03 tabel transisi eksaustif dan paritas domain-DB"
