-- catalog-products: daftar kata terlarang (SEC-28). Awal kosong; diisi pemilik sebelum go-live [VERIFY] (frd-review A6).
INSERT INTO system_settings (key, value, description) VALUES
  ('prohibited_keywords', '[]', 'Kata terlarang pada nama/deskripsi produk (case-insensitive); produk cocok diberi moderation_flag')
ON CONFLICT (key) DO NOTHING;
