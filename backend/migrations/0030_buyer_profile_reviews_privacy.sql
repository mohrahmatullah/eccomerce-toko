-- buyer-profile-reviews-privacy: persetujuan berversi, ekspor data, ulasan dimoderasi, retensi KYC,
-- dan setting kebijakan [DERIVED]/[VERIFY]. Forward-only.

CREATE TABLE consent_log (
  id          BIGSERIAL PRIMARY KEY,
  user_id     UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  kind        TEXT NOT NULL CHECK (kind IN ('TOS','PRIVACY')),
  version     TEXT NOT NULL CHECK (char_length(version) BETWEEN 1 AND 20),
  accepted_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  ip          INET
);
CREATE INDEX consent_log_user_idx ON consent_log (user_id, kind, id DESC);

CREATE TABLE user_exports (
  id         UUID PRIMARY KEY,
  user_id    UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  status     TEXT NOT NULL DEFAULT 'PENDING' CHECK (status IN ('PENDING','READY','FAILED')),
  object_key TEXT,
  expires_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  CONSTRAINT user_exports_ready_chk CHECK (status <> 'READY' OR (object_key IS NOT NULL AND expires_at IS NOT NULL))
);
CREATE INDEX user_exports_user_idx ON user_exports (user_id, created_at DESC);

-- Penanda penutupan toko untuk hitung mundur retensi KYC.
ALTER TABLE stores ADD COLUMN closed_at TIMESTAMPTZ;

ALTER TABLE reviews
  ADD COLUMN hidden_at     TIMESTAMPTZ,
  ADD COLUMN hidden_reason TEXT CHECK (char_length(hidden_reason) <= 300);
CREATE INDEX reviews_store_visible_idx ON reviews (store_id, created_at DESC, id DESC) WHERE NOT is_hidden;

INSERT INTO system_settings (key, value, description) VALUES
  ('tos_version',                       '"1"', '[DERIVED] Versi Syarat Layanan terkini (persetujuan berversi PRV-01)'),
  ('privacy_version',                   '"1"', '[DERIVED] Versi Kebijakan Privasi terkini (PRV-01)'),
  ('export_cooldown_hours',             '24',  '[DERIVED] Jeda minimum antar permintaan ekspor data pribadi (jam)'),
  ('export_file_ttl_hours',             '24',  '[DERIVED] Masa berlaku berkas ekspor data (jam)'),
  ('retention_dispute_evidence_months', '24',  'FRD §7.6: retensi bukti sengketa sejak keputusan (bulan)'),
  ('retention_kyc_months',               '24',  'FRD §7.6: retensi dokumen KYC sejak toko ditutup (bulan)'),
  ('retention_audit_years',             '5',   'FRD §7.6: retensi minimum log audit admin (tahun)'),
  ('dpo_contact',                       '""',  '[VERIFY] Kontak DPO yang tampil di aplikasi; kosong sampai pemilik mengisi')
ON CONFLICT (key) DO NOTHING;
