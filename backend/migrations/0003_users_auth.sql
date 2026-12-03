-- FRD §5.2: pengguna dan auth. Telepon E.164, password argon2id, token disimpan sebagai hash.
CREATE TABLE users (
  id               UUID PRIMARY KEY,
  role             user_role NOT NULL,
  admin_role       admin_role,
  phone_e164       TEXT,
  email            CITEXT,
  password_hash    TEXT NOT NULL,                 -- argon2id
  full_name        TEXT NOT NULL CHECK (char_length(full_name) BETWEEN 2 AND 60),
  status           account_status NOT NULL DEFAULT 'PENDING_VERIFICATION',
  status_reason    TEXT,
  status_until     TIMESTAMPTZ,
  phone_verified_at TIMESTAMPTZ,
  totp_secret_enc  BYTEA,                         -- khusus ADMIN, terenkripsi
  totp_enabled     BOOLEAN NOT NULL DEFAULT false,
  tos_version      TEXT,
  tos_accepted_at  TIMESTAMPTZ,
  failed_login_count INT NOT NULL DEFAULT 0,
  locked_until     TIMESTAMPTZ,
  last_login_at    TIMESTAMPTZ,
  deleted_at       TIMESTAMPTZ,
  created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
  CONSTRAINT users_phone_fmt CHECK (phone_e164 IS NULL OR phone_e164 ~ '^\+62[0-9]{8,12}$'),
  CONSTRAINT users_admin_fields CHECK ((role='ADMIN' AND admin_role IS NOT NULL AND email IS NOT NULL)
                                    OR (role<>'ADMIN' AND admin_role IS NULL AND phone_e164 IS NOT NULL))
);
CREATE UNIQUE INDEX users_phone_role_uq ON users (phone_e164, role) WHERE phone_e164 IS NOT NULL AND deleted_at IS NULL;
CREATE UNIQUE INDEX users_email_uq ON users (email) WHERE email IS NOT NULL;
CREATE INDEX users_status_idx ON users (role, status);
CREATE TRIGGER users_upd BEFORE UPDATE ON users FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE devices (
  id            UUID PRIMARY KEY,
  user_id       UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  device_fingerprint TEXT NOT NULL,                -- hash (install id + atribut)
  platform      TEXT NOT NULL CHECK (platform IN ('android','web')),
  app_pkg       TEXT NOT NULL,                     -- com.daridanke.buyer | com.daridanke.seller | web-seller | web-admin
  app_version   TEXT,
  fcm_token     TEXT,
  integrity_level TEXT,                            -- hasil Play Integrity terakhir
  is_blocked    BOOLEAN NOT NULL DEFAULT false,
  first_seen_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  last_seen_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (user_id, device_fingerprint)
);
CREATE INDEX devices_fp_idx ON devices (device_fingerprint);

CREATE TABLE refresh_tokens (
  id           UUID PRIMARY KEY,
  user_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  device_id    UUID NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
  family_id    UUID NOT NULL,
  token_hash   BYTEA NOT NULL UNIQUE,              -- sha256
  audience     TEXT NOT NULL,
  expires_at   TIMESTAMPTZ NOT NULL,
  used_at      TIMESTAMPTZ,
  revoked_at   TIMESTAMPTZ,
  created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX refresh_family_idx ON refresh_tokens (family_id);
CREATE INDEX refresh_user_idx ON refresh_tokens (user_id) WHERE revoked_at IS NULL;

CREATE TABLE otp_requests (
  id           UUID PRIMARY KEY,
  phone_e164   TEXT NOT NULL,
  role         user_role NOT NULL,
  purpose      otp_purpose NOT NULL,
  code_hash    BYTEA NOT NULL,                     -- HMAC-SHA256(code, server_secret)
  attempts     INT NOT NULL DEFAULT 0,
  expires_at   TIMESTAMPTZ NOT NULL,
  consumed_at  TIMESTAMPTZ,
  ip           INET,
  device_fingerprint TEXT,
  created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX otp_phone_idx ON otp_requests (phone_e164, created_at DESC);

CREATE TABLE buyer_profiles (
  user_id        UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
  trust          trust_tier NOT NULL DEFAULT 'NEW',
  completed_orders INT NOT NULL DEFAULT 0,
  cod_blocked_until TIMESTAMPTZ,
  avg_rating     NUMERIC(3,2),
  wa_notify      BOOLEAN NOT NULL DEFAULT false
);

CREATE TABLE buyer_addresses (
  id           UUID PRIMARY KEY,
  user_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  label        TEXT NOT NULL,
  recipient_name TEXT NOT NULL,
  recipient_phone TEXT NOT NULL CHECK (recipient_phone ~ '^\+62[0-9]{8,12}$'),
  address_text TEXT NOT NULL CHECK (char_length(address_text) BETWEEN 5 AND 300),
  landmark     TEXT,
  location     GEOGRAPHY(Point,4326) NOT NULL,
  is_default   BOOLEAN NOT NULL DEFAULT false,
  deleted_at   TIMESTAMPTZ,
  created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX buyer_addr_user_idx ON buyer_addresses (user_id) WHERE deleted_at IS NULL;
