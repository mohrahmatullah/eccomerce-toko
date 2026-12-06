#!/usr/bin/env bash
# E2E cart-checkout-cod di emulator (butuh adb, Maestro, backend E2E di :8080, psql; `source ~/development/env.sh`).
#   scripts/e2e-checkout.sh seed   semai toko uji di sekitar titik emulator
#   scripts/e2e-checkout.sh all    C01 dan C02 (lokasi emulator diatur dengan `adb emu geo fix`, bukan setLocation Maestro)
set -euo pipefail
cd "$(dirname "$0")/.."
FLOWS=.maestro/flows/cart-checkout-cod
DB="${E2E_DATABASE_URL:-postgres://daridanke:daridanke@localhost:5433/daridanke_e2e}"
BASE_LNG=106.8166; BASE_LAT=-6.2001
geo() { adb emu geo fix "$1" "$2" >/dev/null; sleep 2; }

seed() {
  psql "$DB" -q <<SQL
DELETE FROM order_items WHERE order_id IN (SELECT id FROM orders WHERE store_id = '00000000-0000-0000-7002-0000000000c1');
DELETE FROM orders WHERE store_id = '00000000-0000-0000-7002-0000000000c1';
DELETE FROM cart_items WHERE product_id = '00000000-0000-0000-7003-0000000000c1';
DELETE FROM products WHERE store_id = '00000000-0000-0000-7002-0000000000c1';
DELETE FROM stores WHERE id = '00000000-0000-0000-7002-0000000000c1';
DELETE FROM users WHERE id = '00000000-0000-0000-7001-0000000000c1';
INSERT INTO categories (id, name, slug) VALUES ('00000000-0000-0000-7000-0000000000c1', 'Sayur Beli', 'sayur-beli') ON CONFLICT DO NOTHING;
INSERT INTO users (id, role, phone_e164, password_hash, full_name, status)
VALUES ('00000000-0000-0000-7001-0000000000c1', 'SELLER', '+628997002001', 'x', 'Penjual Beli', 'ACTIVE');
INSERT INTO stores (id, owner_id, name, slug, address_text, location, delivery_radius_m, status, is_open_manual, fee_mode, fee_flat, min_order_amount)
VALUES ('00000000-0000-0000-7002-0000000000c1', '00000000-0000-0000-7001-0000000000c1', 'Toko Beli Uji', 'toko-beli-uji', 'Jl. Uji',
        ST_Project(ST_SetSRID(ST_MakePoint($BASE_LNG, $BASE_LAT), 4326)::geography, 500, radians(90))::geography, 3000, 'ACTIVE', true, 'FLAT', 3000, 0);
INSERT INTO products (id, store_id, category_id, name, price, unit, qty_step, min_qty, track_stock, stock)
VALUES ('00000000-0000-0000-7003-0000000000c1', '00000000-0000-0000-7002-0000000000c1', '00000000-0000-0000-7000-0000000000c1', 'Tomat Beli', 18000, 'kg', 0.5, 0.5, true, 100);
SQL
}

case "${1:-}" in
  seed) seed ;;
  all)
    seed
    geo "$BASE_LNG" "$BASE_LAT"
    maestro test "$FLOWS/cart-checkout-cod-C01.yaml"
    maestro test "$FLOWS/cart-checkout-cod-C02.yaml"
    ;;
  *) echo "pakai: $0 seed|all" >&2; exit 2 ;;
esac
