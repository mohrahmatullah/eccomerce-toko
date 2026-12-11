#!/usr/bin/env bash
# hardening-release-E05 (NFR-03): beberapa worker/API tidak memproses job atau notifikasi dua kali (SKIP LOCKED).
source "$(dirname "$0")/lib.sh"
cd "$ROOT/backend"
cargo test -q --workspace --test job_runner_concurrency --test outbox_tx 2>&1 | grep -E "^test result|FAILED"
grep -rq 'SKIP LOCKED' crates/worker/src/runner.rs || fail "runner tanpa SKIP LOCKED"
grep -q 'max_connections(20)' crates/api/src/main.rs || fail "pool maks 20 per instance tidak ditemukan"
ok "E05 klaim job SKIP LOCKED teruji pada runner paralel (proses dua API + dua worker nyata = NEEDS-HUMAN/staging)"
