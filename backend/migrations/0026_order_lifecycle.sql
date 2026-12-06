-- order-lifecycle-handover: kolom turunan untuk PIN (view_count, flag lockout), posisi terakhir penjual
-- (T13, T12), waktu gagal antar, dan empat setting [DERIVED]/[VERIFY].
ALTER TABLE order_handovers
  ADD COLUMN IF NOT EXISTS view_count INT NOT NULL DEFAULT 0,
  ADD COLUMN IF NOT EXISTS lockout_flagged_at TIMESTAMPTZ,
  ADD COLUMN IF NOT EXISTS issued_at TIMESTAMPTZ NOT NULL DEFAULT now();

ALTER TABLE orders
  ADD COLUMN IF NOT EXISTS seller_last_gps GEOGRAPHY(Point,4326),
  ADD COLUMN IF NOT EXISTS seller_last_gps_at TIMESTAMPTZ,
  ADD COLUMN IF NOT EXISTS seller_arrived_at TIMESTAMPTZ,
  ADD COLUMN IF NOT EXISTS delivery_failed_at TIMESTAMPTZ;

ALTER TABLE order_delivery_failures
  ADD COLUMN IF NOT EXISTS failed_at TIMESTAMPTZ NOT NULL DEFAULT now();

-- Bukti serah-terima dan gagal antar permanen untuk mediasi: tidak dapat dihapus lewat aplikasi.
REVOKE DELETE, TRUNCATE ON order_handovers, order_delivery_failures FROM PUBLIC;
REVOKE DELETE, TRUNCATE ON order_handovers, order_delivery_failures FROM daridanke_app;

INSERT INTO system_settings (key, value, description) VALUES
  ('dispatch_radius_tolerance_m', '100', '[DERIVED][VERIFY: ditetapkan 100 m] Toleransi GPS penjual di luar radius toko saat Mulai antar (m)'),
  ('require_handover_photo', 'false', '[DERIVED] Foto bukti serah-terima wajib (selalu wajib bila override jarak)'),
  ('mask_phone', 'true', '[DERIVED] Samarkan nomor pembeli di daftar penjual sebelum ACCEPTED'),
  ('strike_expiry_days', '90', '[DERIVED] Masa berlaku strike (hari), FRD §6.10 strike_decay')
ON CONFLICT (key) DO NOTHING;
