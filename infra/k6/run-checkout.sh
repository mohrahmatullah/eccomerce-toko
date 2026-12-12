#!/usr/bin/env bash
# cart-checkout-cod 9.2: DB k6 baru + migrasi + satu toko/produk, API release di :8081, lalu k6 via Docker.
# Hasil disimpan ke infra/k6/results/checkout.txt. Butuh: docker compose -f infra/docker-compose.yml up -d
set -euo pipefail
cd "$(dirname "$0")/../.."
export PATH="$HOME/.cargo/bin:$PATH"
PG_ADMIN_URL="${K6_PG_ADMIN_URL:-postgres://daridanke:daridanke@localhost:5433/postgres}"
DB_NAME="daridanke_k6"
E2E_REDIS_URL="redis://localhost:6379/6"
eval "$(grep '^export' e2e/support/start-api.sh)"
export BIND_ADDR=127.0.0.1:8081 ENABLE_TEST_ROUTES=false

psql "$PG_ADMIN_URL" -qc "DROP DATABASE IF EXISTS ${DB_NAME} WITH (FORCE)" -c "CREATE DATABASE ${DB_NAME}"
sqlx migrate run --source backend/migrations >/dev/null
docker compose -f infra/docker-compose.yml exec -T redis redis-cli -n 6 flushdb >/dev/null
PRODUCT_ID=$(psql "$DATABASE_URL" -Atq <<'SQL'
INSERT INTO users (id, role, phone_e164, password_hash, full_name, status) VALUES ('00000000-0000-0000-7001-0000000000b1', 'SELLER', '+628997001001', 'x', 'Penjual Beban', 'ACTIVE');
INSERT INTO stores (id, owner_id, name, slug, address_text, location, delivery_radius_m, status, is_open_manual, fee_mode, fee_flat, min_order_amount)
VALUES ('00000000-0000-0000-7002-0000000000b1', '00000000-0000-0000-7001-0000000000b1', 'Toko Beban', 'toko-beban', 'Jl. Beban',
        ST_SetSRID(ST_MakePoint(106.8166, -6.2001), 4326)::geography, 3000, 'ACTIVE', true, 'FLAT', 3000, 0);
INSERT INTO categories (id, name, slug) VALUES ('00000000-0000-0000-7000-0000000000bb', 'Sayur Beban', 'sayur-beban-co');
INSERT INTO products (id, store_id, category_id, name, price, unit, qty_step, min_qty, track_stock, stock)
VALUES ('00000000-0000-0000-7003-0000000000b1', '00000000-0000-0000-7002-0000000000b1', '00000000-0000-0000-7000-0000000000bb', 'Tomat Beban', 18000, 'kg', 0.5, 0.5, false, 0)
RETURNING id;
SQL
)

(cd backend && cargo build -q -p api --release)
backend/target/release/api --mode api >/tmp/k6-api.log 2>&1 &
API_PID=$!
trap 'kill $API_PID 2>/dev/null || true' EXIT
for _ in $(seq 1 60); do curl -fsS http://127.0.0.1:8081/healthz >/dev/null 2>&1 && break; sleep 0.5; done

docker run --rm -i --network host -e API_URL=http://127.0.0.1:8081 -e PRODUCT_ID="$PRODUCT_ID" grafana/k6:latest run - < infra/k6/checkout.js | tee infra/k6/results/checkout.txt
