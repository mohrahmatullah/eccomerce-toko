-- auth-rbac-isolation 2.8 [DERIVED]: batas akun pembeli per perangkat (FRD SEC-20 menyebut 3 tanpa kunci setting).
INSERT INTO system_settings (key, value, description) VALUES
  ('device_max_buyer_accounts', '3', '[DERIVED] Maksimum akun pembeli aktif per perangkat');
