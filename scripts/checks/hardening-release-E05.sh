#!/usr/bin/env bash
# hardening-release-E05 (NFR-03): 2 API + 2 worker (proses nyata, satu DB) tidak memproses job dua kali (SKIP LOCKED).
# Bagian 1: tes runner paralel + guard statis. Bagian 2: empat proses biner `api` terhadap DB sementara;
# 300 job STRIKE_DECAY harus selesai dengan attempts=1 (klaim ganda akan menaikkan attempts) dan kedua API sehat.
source "$(dirname "$0")/lib.sh"
cd "$ROOT/backend"
cargo test -q --workspace --test job_runner_concurrency --test outbox_tx 2>&1 | grep -E "^test result|FAILED"
grep -rq 'SKIP LOCKED' crates/worker/src/runner.rs || fail "runner tanpa SKIP LOCKED"
grep -q 'max_connections(20)' crates/api/src/main.rs || fail "pool maks 20 per instance tidak ditemukan"

cargo build -q -p api
BIN="$ROOT/backend/target/debug/api"
db="hr_e05_$$"
pids=()
cleanup() {
  for p in "${pids[@]:-}"; do [ -n "$p" ] && kill "$p" 2>/dev/null || true; done
  wait 2>/dev/null || true
  psql "$PG_ADMIN_URL" -qc "DROP DATABASE IF EXISTS $db WITH (FORCE)" >/dev/null 2>&1 || true
}
trap cleanup EXIT
psql "$PG_ADMIN_URL" -qc "CREATE DATABASE $db"
export DATABASE_URL="${PG_ADMIN_URL%/*}/$db"
sqlx migrate run --source "$ROOT/backend/migrations" >/dev/null
export APP_ENV=test PASSWORD_PEPPER=pepper-e2e-bukan-rahasia OTP_HMAC_SECRET=otp-e2e-bukan-rahasia
export JWT_SIGNING_KEYS="e2e-1:CQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQk=" JWT_CURRENT_KID=e2e-1
export KEK_KEYS="1:BQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQU=" KEK_CURRENT=1
export CORS_ALLOWED_ORIGINS="http://localhost:5173" METRICS_BASIC_AUTH="metrics:e2e-metrics" APP_URL=https://app.daridanke.id
export S3_ENDPOINT="${S3_ENDPOINT:-http://localhost:9000}" S3_BUCKET="${S3_BUCKET:-daridanke-media}" S3_REGION=us-east-1
export S3_ACCESS_KEY="${S3_ACCESS_KEY:-minioadmin}" S3_SECRET_KEY="${S3_SECRET_KEY:-minioadmin}"
export REDIS_URL="redis://localhost:6379/6"

psql "$DATABASE_URL" -qc "INSERT INTO jobs (id, job_type, run_at, payload, dedupe_key)
  SELECT gen_random_uuid(), 'STRIKE_DECAY', now() - interval '1 second', '{}', 'e05:' || g FROM generate_series(1, 300) g"
BIND_ADDR=127.0.0.1:18081 "$BIN" --mode api >/dev/null 2>&1 & pids+=($!)
BIND_ADDR=127.0.0.1:18082 "$BIN" --mode api >/dev/null 2>&1 & pids+=($!)
"$BIN" --mode worker >/dev/null 2>&1 & pids+=($!)
"$BIN" --mode worker >/dev/null 2>&1 & pids+=($!)

for _ in $(seq 1 120); do
  open="$(psql "$DATABASE_URL" -Atc "SELECT count(*) FROM jobs WHERE dedupe_key LIKE 'e05:%' AND status IN ('PENDING','RUNNING')")"
  [ "$open" = 0 ] && break
  sleep 0.5
done
[ "$open" = 0 ] || fail "job belum tuntas: $open tersisa"
for p in "${pids[@]}"; do kill -0 "$p" 2>/dev/null || fail "proses $p mati"; done
done_n="$(psql "$DATABASE_URL" -Atc "SELECT count(*) FROM jobs WHERE dedupe_key LIKE 'e05:%' AND status IN ('DONE','SKIPPED') AND attempts = 1")"
[ "$done_n" = 300 ] || fail "hanya $done_n/300 job selesai dengan attempts=1 (klaim ganda atau gagal)"
for port in 18081 18082; do
  [ "$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:$port/healthz")" = 200 ] || fail "API :$port tidak sehat"
done
ok "E05 2 API + 2 worker nyata: 300 job, semua attempts=1, kedua API sehat; runner paralel + SKIP LOCKED"
