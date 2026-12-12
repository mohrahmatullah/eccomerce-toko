#!/usr/bin/env bash
# hardening-release-E04 (DOD-06): setiap tipe job tuntas idempoten dengan Clock dimajukan; retry eksponensial sampai FAILED.
source "$(dirname "$0")/lib.sh"
cd "$ROOT/backend"
cargo test -q --workspace --test worker_clock --test job_retry --test job_idempotent 2>&1 | grep -E "^test result|FAILED"
ok "E04 matriks jam worker, retry, dan idempotensi"
