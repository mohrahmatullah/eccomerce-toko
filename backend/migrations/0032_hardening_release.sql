-- hardening-release 3.6 (RUNBOOK-01): ambang `iat` minimum access token [DERIVED]. 0 = tidak ada pencabutan massal.
-- Diisi CLI `sessions:revoke-all` (detik epoch); JWT dengan `iat` lebih kecil ditolak 401 TOKEN_EXPIRED.
INSERT INTO system_settings (key, value, description) VALUES
  ('auth_min_iat', '0', '[DERIVED] Epoch detik; access token dengan iat lebih kecil ditolak (pencabutan sesi massal)');
