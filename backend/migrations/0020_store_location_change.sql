-- store-onboarding-kyc 3.4: cooldown perubahan lokasi toko [DERIVED] (design.md Gate 0).
INSERT INTO system_settings (key, value, description) VALUES
  ('store_location_change_cooldown_days', '30', '[DERIVED] Jeda minimum antar pengajuan perubahan lokasi toko (hari)')
ON CONFLICT (key) DO NOTHING;

-- Waktu pengajuan terakhir; dikosongkan saat admin menolak agar penolakan tidak menghabiskan jatah.
ALTER TABLE stores ADD COLUMN location_requested_at TIMESTAMPTZ;
