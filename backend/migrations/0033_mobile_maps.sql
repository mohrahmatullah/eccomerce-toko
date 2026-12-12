-- mobile-maps: ukuran kisi pembulatan koordinat toko yang dikirim ke pembeli untuk peta (privasi lokasi penjual).
INSERT INTO system_settings (key, value, description) VALUES
  ('store_map_precision_m', '100', '[DERIVED] Ukuran kisi (m) pembulatan koordinat toko pada peta pembeli; 50-1000');
