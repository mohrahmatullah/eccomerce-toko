-- cart-checkout-cod: konfirmasi pin peta saat selisih GPS-alamat besar, dan dua setting turunan [DERIVED].
ALTER TABLE orders ADD COLUMN IF NOT EXISTS address_gps_mismatch_confirmed BOOLEAN NOT NULL DEFAULT false;

INSERT INTO system_settings (key, value, description) VALUES
  ('cod_max_amount_regular', '500000', 'Batas COD pembeli tier REGULAR (Rupiah) [DERIVED: FRD §4.0 hanya NEW dan TRUSTED]'),
  ('order_max_lines', '30', 'Maksimum jenis produk (baris) per pesanan [DERIVED]')
ON CONFLICT (key) DO NOTHING;
