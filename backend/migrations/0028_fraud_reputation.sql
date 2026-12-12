-- fraud-reputation: strike dibatalkan (reset admin), toko diturunkan peringkat, flag admin, banding akun,
-- dan setting ambang [DERIVED]/[VERIFY] (nilai ditetapkan di design.md "Keputusan saat apply").
ALTER TABLE strikes
  ADD COLUMN IF NOT EXISTS cancelled_at TIMESTAMPTZ,
  ADD COLUMN IF NOT EXISTS cancelled_by UUID REFERENCES users(id),
  ADD COLUMN IF NOT EXISTS cancel_reason TEXT;
CREATE INDEX IF NOT EXISTS strikes_active_idx ON strikes (user_id, created_at) WHERE cancelled_at IS NULL;

ALTER TABLE stores ADD COLUMN IF NOT EXISTS demoted BOOLEAN NOT NULL DEFAULT false;

CREATE TABLE fraud_flags (
  id UUID PRIMARY KEY,
  kind TEXT NOT NULL,                       -- CANCEL_BURST_DEVICE, MULTI_ACCOUNT_DEVICE, REPEAT_STORE_CANCEL, MOCK_GPS_REPEAT, SELLER_SUSPENDED
  subject_type TEXT NOT NULL CHECK (subject_type IN ('USER','DEVICE','STORE')),
  subject_id TEXT NOT NULL,
  detail JSONB NOT NULL DEFAULT '{}',
  status TEXT NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN','REVIEWED')),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX fraud_flags_status_idx ON fraud_flags (status, created_at DESC);
-- Satu flag terbuka per (jenis, subjek): deteksi idempoten.
CREATE UNIQUE INDEX fraud_flags_open_uq ON fraud_flags (kind, subject_type, subject_id) WHERE status = 'OPEN';

CREATE TABLE account_appeals (
  id UUID PRIMARY KEY,
  user_id UUID NOT NULL REFERENCES users(id),
  reason TEXT NOT NULL CHECK (char_length(reason) BETWEEN 1 AND 1000),
  status TEXT NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN','DECIDED')),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX account_appeals_user_idx ON account_appeals (user_id, created_at DESC);

-- Nilai FRD §4.0: strike_threshold_cod_ban=3, strike_threshold_suspend=5, cod_max_amount_* (sudah ada).
INSERT INTO system_settings (key, value, description) VALUES
  ('strike_threshold_blacklist', '7', '[DERIVED] Strike aktif yang memulai blacklist pembeli (SEC-22)'),
  ('cod_ban_days', '7', '[DERIVED] Lama blokir COD pembeli (hari), FRD §4.0'),
  ('strike_window_days', '30', '[DERIVED] Jendela strike untuk ambang COD ban dan peringatan penjual (hari)'),
  ('buyer_suspend_days', '14', '[DERIVED] Lama suspend akun pembeli sebelum ditinjau (hari)'),
  ('seller_demote_ratio_pct', '30', '[DERIVED] Rasio auto-cancel+tolak (%) yang menurunkan peringkat toko'),
  ('seller_demote_min_orders', '10', '[DERIVED] Minimal pesanan dalam jendela agar rasio dihitung'),
  ('seller_demote_window_days', '14', '[DERIVED] Jendela rasio penurunan peringkat (hari)'),
  ('seller_strike_warn_threshold', '3', '[DERIVED] Strike dalam jendela yang memicu peringatan penjual'),
  ('seller_strike_suspend_threshold', '5', '[DERIVED] Strike dalam jendela yang menyuspend toko'),
  ('regular_min_orders', '5', '[DERIVED] Pesanan selesai tanpa strike untuk tier REGULAR'),
  ('trusted_min_orders', '20', '[DERIVED] Pesanan selesai untuk tier TRUSTED'),
  ('trusted_min_avg_rating_x10', '45', '[VERIFY: ditetapkan 4,5] Rating rata-rata minimal TRUSTED, dikali 10'),
  ('pattern_cancel_per_device_24h', '5', '[VERIFY: ditetapkan 5] Pembatalan satu perangkat per 24 jam yang memicu flag'),
  ('pattern_accounts_per_device', '3', '[VERIFY: ditetapkan 3] Akun pembeli aktif satu perangkat yang memicu flag'),
  ('pattern_repeat_store_cancel', '3', '[VERIFY: ditetapkan 3] Pembatalan ke toko yang sama (7 hari) yang memicu flag'),
  ('mock_gps_strike_incidents', '3', '[DERIVED] Insiden MOCK_FLAG dalam 24 jam yang membuat strike MOCK_GPS')
ON CONFLICT (key) DO NOTHING;

-- Template WA peringatan strike penjual (tanpa data pembeli, PIN atau token).
INSERT INTO wa_templates (name, language, category, body_preview, variables) VALUES
 ('peringatan_strike_penjual','id','UTILITY',
  'Peringatan: toko Anda memiliki {{1}} strike aktif. Satu strike lagi menangguhkan toko Anda. Lihat di aplikasi.',
  '[{"name":"jumlah_strike","example":"3"}]')
ON CONFLICT DO NOTHING;
