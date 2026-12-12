-- gps-integrity: ambang skor risiko [DERIVED] (design.md Gate 0) [VERIFY].
INSERT INTO system_settings (key, value, description) VALUES
  ('gps_risk_challenge_min', '30', '[DERIVED] Skor risiko GPS minimum untuk CHALLENGE (minta fix ulang)'),
  ('gps_risk_block_min',     '70', '[DERIVED] Skor risiko GPS minimum untuk BLOCK')
ON CONFLICT (key) DO NOTHING;
