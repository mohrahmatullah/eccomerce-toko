#!/usr/bin/env bash
# Menaikkan API untuk E2E: database baru (migrasi + seed), Redis bersih, lalu server di foreground.
# Dipanggil Playwright (webServer) dari root repo. Butuh stack lokal: docker compose -f infra/docker-compose.yml up -d
set -euo pipefail

PG_ADMIN_URL="${E2E_PG_ADMIN_URL:-postgres://daridanke:daridanke@localhost:5433/postgres}"
DB_NAME="${E2E_DB_NAME:-daridanke_e2e}"
export DATABASE_URL="${PG_ADMIN_URL%/*}/${DB_NAME}"
export REDIS_URL="${E2E_REDIS_URL:-redis://localhost:6379/5}"

psql "$PG_ADMIN_URL" -qc "DROP DATABASE IF EXISTS ${DB_NAME} WITH (FORCE)" -c "CREATE DATABASE ${DB_NAME}"
export PATH="$HOME/.cargo/bin:$PATH"
sqlx migrate run --source backend/migrations >/dev/null
docker compose -f infra/docker-compose.yml exec -T redis redis-cli -n "${REDIS_URL##*/}" flushdb >/dev/null

(cd backend && cargo build -q -p api)

export BIND_ADDR="${BIND_ADDR:-127.0.0.1:8080}"
export PASSWORD_PEPPER="${PASSWORD_PEPPER:-pepper-e2e-bukan-rahasia}"
export APP_ENV=test
export OTP_HMAC_SECRET="${OTP_HMAC_SECRET:-otp-e2e-bukan-rahasia}"
export OTP_TEST_CODE=123456               # hanya dev/test; server menolak bila APP_ENV=prod
export JWT_SIGNING_KEYS="${JWT_SIGNING_KEYS:-e2e-1:CQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQk=}"   # seed uji, bukan rahasia
export JWT_CURRENT_KID="${JWT_CURRENT_KID:-e2e-1}"
export KEK_KEYS="${KEK_KEYS:-1:BQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQU=}"        # kunci uji, bukan rahasia
export KEK_CURRENT="${KEK_CURRENT:-1}"
export ENABLE_TEST_ROUTES=true            # rute /_test/* hanya untuk E2E
export TRUST_PROXY=true                   # X-Forwarded-For dipakai agar tiap tes punya IP sendiri
export CORS_ALLOWED_ORIGINS="http://localhost:5173"
export METRICS_BASIC_AUTH="metrics:e2e-metrics"
exec backend/target/debug/api --mode all
