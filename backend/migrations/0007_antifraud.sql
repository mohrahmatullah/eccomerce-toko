-- FRD §5.2: strike, blacklist, kejadian integritas GPS, kunci idempotensi.
-- Rate limit ada di Redis (§1.5); tabel rate_limit_counters tidak dibuat.
CREATE TABLE strikes (
  id UUID PRIMARY KEY, target strike_target NOT NULL, user_id UUID NOT NULL REFERENCES users(id),
  order_id UUID REFERENCES orders(id),
  code TEXT NOT NULL,   -- BUYER_LATE_CANCEL, BUYER_NO_SHOW, BUYER_FALSE_CLAIM, MOCK_GPS, SELLER_CANCEL, SELLER_AUTO_CANCEL, SELLER_REFUND_DEFAULT, ...
  points SMALLINT NOT NULL DEFAULT 1, note TEXT,
  expires_at TIMESTAMPTZ NOT NULL, created_by actor_type NOT NULL, created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX strikes_user_idx ON strikes (user_id, expires_at);

CREATE TABLE blacklists (
  id UUID PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('PHONE','DEVICE','KTP_HASH','IP')),
  value_hash BYTEA NOT NULL, reason TEXT NOT NULL, created_by UUID REFERENCES users(id),
  expires_at TIMESTAMPTZ, created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (kind, value_hash)
);

CREATE TABLE gps_integrity_events (
  id BIGSERIAL PRIMARY KEY, user_id UUID REFERENCES users(id), device_id UUID REFERENCES devices(id),
  event TEXT NOT NULL,  -- MOCK_FLAG, INTEGRITY_FAIL, IMPOSSIBLE_SPEED, ACCURACY_ANOMALY, ADDRESS_MISMATCH
  point GEOGRAPHY(Point,4326), accuracy_m REAL, detail JSONB, created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX gie_user_idx ON gps_integrity_events (user_id, created_at DESC);

CREATE TABLE idempotency_keys (
  key UUID NOT NULL, user_id UUID NOT NULL, endpoint TEXT NOT NULL, request_hash BYTEA NOT NULL,
  response_status SMALLINT, response_body JSONB, created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (user_id, endpoint, key)
);

