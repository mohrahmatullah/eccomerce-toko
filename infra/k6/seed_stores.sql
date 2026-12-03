-- 5.000 toko sintetis ACTIVE di sekitar Jakarta untuk anggaran k6 (C14, E03; FRD §7.5).
-- Aman diulang: ON CONFLICT DO NOTHING. Hanya untuk database uji/k6, bukan produksi.
INSERT INTO users (id, role, phone_e164, password_hash, full_name, status)
SELECT ('00000000-0000-0000-5000-' || lpad(n::text, 12, '0'))::uuid, 'SELLER',
       '+62899' || lpad(n::text, 8, '0'), 'argon2id$sintetis', 'Penjual Sintetis ' || n, 'ACTIVE'
FROM generate_series(1, 5000) n
ON CONFLICT DO NOTHING;

INSERT INTO stores (id, owner_id, name, slug, address_text, location, delivery_radius_m, status)
SELECT ('00000000-0000-0000-5001-' || lpad(n::text, 12, '0'))::uuid,
       ('00000000-0000-0000-5000-' || lpad(n::text, 12, '0'))::uuid,
       'Toko Sintetis ' || n, 'toko-sintetis-' || n, 'Jl. Sintetis No. ' || n,
       -- kotak ~40 km x 40 km di sekitar Jakarta, sebaran seragam deterministik
       ST_SetSRID(ST_MakePoint(106.6 + ((n * 7919) % 4000) / 10000.0, -6.4 + ((n * 104729) % 4000) / 10000.0), 4326)::geography,
       1000 + (n % 5) * 1000, 'ACTIVE'
FROM generate_series(1, 5000) n
ON CONFLICT DO NOTHING;

ANALYZE stores;
