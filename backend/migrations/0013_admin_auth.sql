-- auth-rbac-isolation 3.1-3.2: jendela re-auth admin, anti-replay TOTP, kode pemulihan sekali pakai.
ALTER TABLE users ADD COLUMN reauth_at TIMESTAMPTZ;
ALTER TABLE users ADD COLUMN totp_last_step BIGINT;

CREATE TABLE admin_recovery_codes (
  id         UUID PRIMARY KEY,
  user_id    UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  code_hash  BYTEA NOT NULL UNIQUE,                -- SHA-256 kode (huruf kecil, tanpa strip)
  used_at    TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX admin_recovery_user_idx ON admin_recovery_codes (user_id) WHERE used_at IS NULL;

INSERT INTO system_settings (key, value, description) VALUES
  ('admin_session_ttl_hours',  '8',   '[DERIVED] Umur sesi admin (jam; FRD SEC-02 menyebut 8 jam)'),
  ('admin_reauth_window_sec',  '300', '[DERIVED] Jendela re-auth untuk aksi sensitif admin (detik)'),
  ('admin_mfa_token_ttl_sec',  '300', '[DERIVED] Umur mfa_token antara login dan verifikasi TOTP (detik)');
