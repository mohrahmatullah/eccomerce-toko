#!/usr/bin/env bash
# Anggaran k6 (C14): DB k6 baru + migrasi + seed 5.000 toko, API di :8081, lalu k6 (via Docker, tanpa instal lokal).
# Butuh: docker compose -f infra/docker-compose.yml up -d
set -euo pipefail
cd "$(dirname "$0")/../.."
export PATH="$HOME/.cargo/bin:$PATH"

PG_ADMIN_URL="${K6_PG_ADMIN_URL:-postgres://daridanke:daridanke@localhost:5433/postgres}"
DB_NAME="daridanke_k6"
export DATABASE_URL="${PG_ADMIN_URL%/*}/${DB_NAME}"

psql "$PG_ADMIN_URL" -qc "DROP DATABASE IF EXISTS ${DB_NAME} WITH (FORCE)" -c "CREATE DATABASE ${DB_NAME}"
sqlx migrate run --source backend/migrations >/dev/null
psql "$DATABASE_URL" -q -f infra/k6/seed_stores.sql
echo "toko tersemai: $(psql "$DATABASE_URL" -Atc "SELECT count(*) FROM stores WHERE status='ACTIVE'")"

(cd backend && cargo build -q -p api --release)
export REDIS_URL="redis://localhost:6379/6" BIND_ADDR=127.0.0.1:8081 PASSWORD_PEPPER=pepper-k6 \
       ENABLE_TEST_ROUTES=true TRUST_PROXY=true APP_ENV=test
# Kunci uji (bukan rahasia), sama dengan e2e/support/start-api.sh: API menolak start tanpa rahasia ini.
export OTP_HMAC_SECRET=otp-k6-bukan-rahasia OTP_TEST_CODE=123456
export JWT_SIGNING_KEYS="k6-1:CQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQk=" JWT_CURRENT_KID=k6-1
export KEK_KEYS="1:BQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQU=" KEK_CURRENT=1
export S3_ENDPOINT=http://localhost:9000 S3_BUCKET=daridanke-media S3_REGION=us-east-1 S3_ACCESS_KEY=minioadmin S3_SECRET_KEY=minioadmin
backend/target/release/api --mode api >/tmp/k6-api.log 2>&1 &
API_PID=$!
trap 'kill $API_PID 2>/dev/null || true' EXIT
for _ in $(seq 1 50); do curl -fsS http://127.0.0.1:8081/healthz >/dev/null 2>&1 && break; sleep 0.2; done
curl -fsS http://127.0.0.1:8081/healthz >/dev/null || { echo "API k6 tidak naik:"; tail -5 /tmp/k6-api.log; exit 1; }

docker run --rm -i --network host -e API_URL=http://127.0.0.1:8081 grafana/k6:latest run - < infra/k6/discovery.js
