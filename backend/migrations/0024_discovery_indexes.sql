-- discovery-radius: indeks komposit untuk produk per toko yang tampil di discovery (aktif, belum dihapus).
-- Indeks spasial `stores_loc_gix` dan trigram `stores_name_trgm`/`products_name_trgm` sudah ada di 0004.
CREATE INDEX IF NOT EXISTS products_store_status_idx
  ON products (store_id, status) WHERE deleted_at IS NULL;

-- FRD §5.3: koordinat harus di dalam bounding box Indonesia kecuali setting ini true (SYS-03).
INSERT INTO system_settings (key, value, description) VALUES
  ('allow_non_id', 'false', 'Izinkan koordinat di luar Indonesia pada discovery (hanya uji/pengembangan)')
ON CONFLICT (key) DO NOTHING;
