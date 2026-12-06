#!/usr/bin/env bash
# E2E discovery-radius di emulator (butuh adb, Maestro, backend E2E di :8080, psql; `source ~/development/env.sh`).
#   scripts/e2e-discovery.sh seed   semai toko uji di sekitar titik emulator
#   scripts/e2e-discovery.sh all    C01, C02, E01, E07 (lokasi emulator diatur dengan `adb emu geo fix`,
#                                   bukan setLocation Maestro: itu memakai provider tiruan sehingga fix ditandai mock)
set -euo pipefail
cd "$(dirname "$0")/.."
FLOWS=.maestro/flows/discovery-radius
DB="${E2E_DATABASE_URL:-postgres://daridanke:daridanke@localhost:5433/daridanke_e2e}"
BASE_LNG=106.8166; BASE_LAT=-6.2001
geo() { adb emu geo fix "$1" "$2" >/dev/null; sleep 2; }

seed() {
  psql "$DB" -q <<SQL
DELETE FROM products WHERE store_id IN (SELECT id FROM stores WHERE name LIKE 'Toko Uji %');
DELETE FROM stores WHERE name LIKE 'Toko Uji %';
DELETE FROM users WHERE full_name LIKE 'Penjual Uji %';
INSERT INTO categories (id, name, slug) VALUES ('00000000-0000-0000-7000-000000000001', 'Sayur Uji', 'sayur-uji') ON CONFLICT DO NOTHING;
WITH s(n, name, dist, radius, tiers) AS (VALUES
  (1, 'Toko Uji A', 760,  3000, NULL::jsonb),
  (2, 'Toko Uji D', 1500, 3000, '[{"up_to_m":1000,"fee":0},{"up_to_m":3000,"fee":5000}]'::jsonb),
  (3, 'Toko Uji B', 2000, 1000, NULL::jsonb)),
u AS (INSERT INTO users (id, role, phone_e164, password_hash, full_name, status)
      SELECT ('00000000-0000-0000-7001-' || lpad(n::text, 12, '0'))::uuid, 'SELLER', '+62899700' || lpad(n::text, 5, '0'), 'x', 'Penjual Uji ' || n, 'ACTIVE' FROM s RETURNING id)
INSERT INTO stores (id, owner_id, name, slug, address_text, location, delivery_radius_m, status, is_open_manual, fee_mode, fee_tiers)
SELECT ('00000000-0000-0000-7002-' || lpad(n::text, 12, '0'))::uuid, ('00000000-0000-0000-7001-' || lpad(n::text, 12, '0'))::uuid,
       name, 'uji-' || n, 'Jl. Uji', ST_Project(ST_SetSRID(ST_MakePoint($BASE_LNG, $BASE_LAT), 4326)::geography, dist, radians(90))::geography,
       radius, 'ACTIVE', true, CASE WHEN tiers IS NULL THEN 'FREE' ELSE 'TIERED' END::delivery_fee_mode, tiers FROM s;
INSERT INTO products (id, store_id, category_id, name, price, unit, track_stock, stock)
VALUES (gen_random_uuid(), '00000000-0000-0000-7002-000000000001', '00000000-0000-0000-7000-000000000001', 'Tomat Uji', 18000, 'kg', true, 3);
SQL
}

case "${1:-}" in
  seed) seed ;;
  all)
    seed
    geo "$BASE_LNG" "$BASE_LAT"
    maestro test "$FLOWS/discovery-radius-C01.yaml"
    maestro test "$FLOWS/discovery-radius-C02.yaml"
    geo 115.0 -2.5                      # E01: area tanpa toko
    maestro test "$FLOWS/discovery-radius-E01.yaml"
    geo "$BASE_LNG" "$BASE_LAT"         # E07: pindah ~250 m ke barat saat flow berjalan
    maestro test "$FLOWS/discovery-radius-E07.yaml" & pid=$!
    # login + beranda butuh ~30 dtk; flow lalu menunggu sampai 60 dtk untuk jarak baru
    sleep 45; geo 106.8143 -6.2001
    wait "$pid"
    geo "$BASE_LNG" "$BASE_LAT"
    ;;
  *) echo "pakai: $0 seed|all" >&2; exit 2 ;;
esac
