-- Fixture backup uji untuk E10 (hardening-release 7.1): data kecil lintas tabel kunci agar restore-drill tidak
-- membandingkan tabel kosong. Dijalankan terhadap DB uji sementara yang sudah bermigrasi; nomor/ID tetap (fiktif).
INSERT INTO users (id, role, phone_e164, password_hash, full_name, status) VALUES
  ('00000000-0000-4000-8000-0000000000a1', 'BUYER',  '+6281299900001', 'argon2id$fixture', 'Pembeli Drill', 'ACTIVE'),
  ('00000000-0000-4000-8000-0000000000a2', 'SELLER', '+6281299900002', 'argon2id$fixture', 'Penjual Drill', 'ACTIVE');
INSERT INTO stores (id, owner_id, name, slug, address_text, location, delivery_radius_m) VALUES
  ('00000000-0000-4000-8000-0000000000b1', '00000000-0000-4000-8000-0000000000a2', 'Toko Drill', 'toko-drill',
   'Jl. Uji 1', ST_SetSRID(ST_MakePoint(106.8, -6.2), 4326)::geography, 3000);
