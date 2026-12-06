#!/usr/bin/env bash
# discovery-radius 8.2: DB k6 baru + migrasi + 5.000 toko (+ produk), API release di :8081, lalu k6 via Docker.
# Hasil disimpan ke infra/k6/results/discovery-radius.txt. Butuh: docker compose -f infra/docker-compose.yml up -d
set -euo pipefail
cd "$(dirname "$0")/../.."
export PATH="$HOME/.cargo/bin:$PATH"
PG_ADMIN_URL="${K6_PG_ADMIN_URL:-postgres://daridanke:daridanke@localhost:5433/postgres}"
DB_NAME="daridanke_k6"
E2E_REDIS_URL="redis://localhost:6379/6"
# Env aplikasi sama dengan E2E (kunci uji, OTP tetap); hanya baris `export` dari start-api.sh dipakai.
eval "$(grep '^export' e2e/support/start-api.sh)"
export BIND_ADDR=127.0.0.1:8081 ENABLE_TEST_ROUTES=false

psql "$PG_ADMIN_URL" -qc "DROP DATABASE IF EXISTS ${DB_NAME} WITH (FORCE)" -c "CREATE DATABASE ${DB_NAME}"
sqlx migrate run --source backend/migrations >/dev/null
docker compose -f infra/docker-compose.yml exec -T redis redis-cli -n 6 flushdb >/dev/null
psql "$DATABASE_URL" -q -f e2e/fixtures/load/seed-stores.sql
psql "$DATABASE_URL" -q <<'SQL'
INSERT INTO categories (id, name, slug) VALUES ('00000000-0000-0000-7000-0000000000aa', 'Sayur Beban', 'sayur-beban') ON CONFLICT DO NOTHING;
INSERT INTO products (id, store_id, category_id, name, price, unit, track_stock, stock)
SELECT gen_random_uuid(), s.id, '00000000-0000-0000-7000-0000000000aa', 'Produk Beban ' || g, 5000 + g * 1000, 'kg', true, 10
FROM stores s, generate_series(1, 3) g WHERE s.name LIKE 'Toko Sintetis %';
ANALYZE products;
SQL
echo "toko: $(psql "$DATABASE_URL" -Atc "SELECT count(*) FROM stores WHERE status='ACTIVE'"), produk: $(psql "$DATABASE_URL" -Atc "SELECT count(*) FROM products")"

(cd backend && cargo build -q -p api --release)
backend/target/release/api --mode api >/tmp/k6-api.log 2>&1 &
API_PID=$!
trap 'kill $API_PID 2>/dev/null || true' EXIT
for _ in $(seq 1 60); do curl -fsS http://127.0.0.1:8081/healthz >/dev/null 2>&1 && break; sleep 0.5; done

docker run --rm -i --network host -e API_URL=http://127.0.0.1:8081 grafana/k6:latest run - < infra/k6/discovery-radius.js | tee infra/k6/results/discovery-radius.txt
