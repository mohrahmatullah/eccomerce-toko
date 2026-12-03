-- FRD §5.2: pesanan, item, riwayat, trigger transisi (22 pasangan, termasuk T21), serah-terima.
-- order_code_seq dibuang (frd-review A13): order_code acak, bukan berurutan.
CREATE TABLE orders (
  id               UUID PRIMARY KEY,
  order_code       TEXT NOT NULL UNIQUE,           -- DDK-YYYYMMDD-XXXX (acak, bukan berurutan)
  short_code       TEXT NOT NULL UNIQUE,           -- untuk deep link /o/{short_code}
  buyer_id         UUID NOT NULL REFERENCES users(id),
  store_id         UUID NOT NULL REFERENCES stores(id),
  status           order_status NOT NULL DEFAULT 'PENDING_SELLER',
  version          INT NOT NULL DEFAULT 1,
  payment_method   TEXT NOT NULL DEFAULT 'COD' CHECK (payment_method = 'COD'),
  subtotal_amount  BIGINT NOT NULL CHECK (subtotal_amount >= 0),
  delivery_fee     BIGINT NOT NULL CHECK (delivery_fee >= 0),
  platform_fee     BIGINT NOT NULL DEFAULT 0 CHECK (platform_fee >= 0),
  total_amount     BIGINT NOT NULL CHECK (total_amount = subtotal_amount + delivery_fee),
  -- snapshot alamat & lokasi
  recipient_name   TEXT NOT NULL,
  recipient_phone  TEXT NOT NULL,
  address_text     TEXT NOT NULL,
  landmark         TEXT,
  delivery_point   GEOGRAPHY(Point,4326) NOT NULL,
  buyer_gps_point  GEOGRAPHY(Point,4326) NOT NULL,
  store_point_snapshot GEOGRAPHY(Point,4326) NOT NULL,
  store_radius_snapshot_m INT NOT NULL,
  distance_m       INT NOT NULL CHECK (distance_m >= 0),
  buyer_note       TEXT CHECK (char_length(buyer_note) <= 200),
  idempotency_key  UUID NOT NULL,
  expires_at       TIMESTAMPTZ,                    -- batas respons penjual
  dispatch_deadline_at TIMESTAMPTZ,
  accepted_at TIMESTAMPTZ, preparing_at TIMESTAMPTZ, dispatched_at TIMESTAMPTZ,
  delivered_at TIMESTAMPTZ, completed_at TIMESTAMPTZ, cancelled_at TIMESTAMPTZ,
  complaint_deadline_at TIMESTAMPTZ,
  cancel_reason    TEXT,
  cancelled_by     actor_type,
  seller_phone_revealed BOOLEAN NOT NULL DEFAULT false,
  buyer_integrity_ok BOOLEAN NOT NULL DEFAULT true,
  created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (buyer_id, idempotency_key)
);
CREATE INDEX orders_buyer_idx  ON orders (buyer_id, created_at DESC);
CREATE INDEX orders_store_idx  ON orders (store_id, status, created_at DESC);
CREATE INDEX orders_status_idx ON orders (status) WHERE status IN ('PENDING_SELLER','ACCEPTED','PREPARING','OUT_FOR_DELIVERY','DISPUTED');
CREATE TRIGGER orders_upd BEFORE UPDATE ON orders FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE order_items (
  id            UUID PRIMARY KEY,
  order_id      UUID NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
  product_id    UUID NOT NULL REFERENCES products(id),
  product_name  TEXT NOT NULL,                      -- snapshot
  unit          unit_type NOT NULL,
  unit_price    BIGINT NOT NULL CHECK (unit_price > 0),
  qty           NUMERIC(8,3) NOT NULL CHECK (qty > 0),
  line_total    BIGINT NOT NULL CHECK (line_total >= 0),
  note          TEXT,
  stock_deducted BOOLEAN NOT NULL DEFAULT false
);
CREATE INDEX order_items_order_idx ON order_items (order_id);

CREATE TABLE order_status_history (
  id          BIGSERIAL PRIMARY KEY,
  order_id    UUID NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
  from_status order_status,
  to_status   order_status NOT NULL,
  actor       actor_type NOT NULL,
  actor_id    UUID,
  reason      TEXT,
  meta        JSONB NOT NULL DEFAULT '{}',          -- gps, integrity, ip, device
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX osh_order_idx ON order_status_history (order_id, id);

-- Validasi transisi di level DB (pertahanan berlapis)
CREATE OR REPLACE FUNCTION enforce_order_transition() RETURNS trigger AS $$
DECLARE ok BOOLEAN;
BEGIN
  IF NEW.status = OLD.status THEN RETURN NEW; END IF;
  ok := (OLD.status, NEW.status) IN (
    ('PENDING_SELLER','ACCEPTED'),('PENDING_SELLER','REJECTED_BY_SELLER'),('PENDING_SELLER','CANCELLED_BY_BUYER'),('PENDING_SELLER','AUTO_CANCELLED'),
    ('ACCEPTED','PREPARING'),('ACCEPTED','CANCELLED_BY_BUYER'),('ACCEPTED','CANCELLED_BY_SELLER'),('ACCEPTED','AUTO_CANCELLED'),
    ('PREPARING','OUT_FOR_DELIVERY'),('PREPARING','CANCELLED_BY_BUYER'),('PREPARING','CANCELLED_BY_SELLER'),('PREPARING','AUTO_CANCELLED'),
    ('OUT_FOR_DELIVERY','DELIVERED_PAID'),('OUT_FOR_DELIVERY','DELIVERY_FAILED'),('OUT_FOR_DELIVERY','CANCELLED_BY_BUYER'),('OUT_FOR_DELIVERY','DISPUTED'),
    ('DELIVERED_PAID','COMPLETED'),('DELIVERED_PAID','DISPUTED'),
    ('DISPUTED','REFUNDED'),('DISPUTED','COMPLETED'),('DISPUTED','DELIVERY_FAILED'),
    ('DELIVERY_FAILED','DISPUTED')
  );
  IF NOT ok THEN RAISE EXCEPTION 'INVALID_STATE_TRANSITION % -> %', OLD.status, NEW.status USING ERRCODE='P0001'; END IF;
  NEW.version := OLD.version + 1;
  RETURN NEW;
END; $$ LANGUAGE plpgsql;
CREATE TRIGGER orders_transition BEFORE UPDATE OF status ON orders FOR EACH ROW EXECUTE FUNCTION enforce_order_transition();
-- Catatan: ('DELIVERY_FAILED','DISPUTED') = pembeli menyanggah dalam 24 jam (lihat T12); T19 mengembalikan ke DELIVERY_FAILED.

CREATE TABLE order_handovers (
  order_id      UUID PRIMARY KEY REFERENCES orders(id) ON DELETE CASCADE,
  pin_hash      TEXT NOT NULL,                      -- argon2id
  pin_encrypted BYTEA NOT NULL,                     -- AES-GCM, agar dapat ditampilkan ulang ke pembeli
  expires_at    TIMESTAMPTZ NOT NULL,
  attempts      INT NOT NULL DEFAULT 0,
  locked_until  TIMESTAMPTZ,
  reissue_count INT NOT NULL DEFAULT 0,
  verified_at   TIMESTAMPTZ,
  seller_gps    GEOGRAPHY(Point,4326),
  seller_distance_m INT,
  photo_media_id UUID REFERENCES media_files(id),
  override_reason TEXT,
  created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE order_delivery_failures (
  order_id UUID PRIMARY KEY REFERENCES orders(id) ON DELETE CASCADE,
  seller_gps GEOGRAPHY(Point,4326) NOT NULL, distance_m INT NOT NULL,
  waited_minutes INT NOT NULL, note TEXT, photo_media_id UUID REFERENCES media_files(id),
  contact_attempts INT NOT NULL DEFAULT 0, created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE order_messages (                       -- chat order terbatas, tanpa lampiran nomor
  id BIGSERIAL PRIMARY KEY, order_id UUID NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
  sender_id UUID NOT NULL REFERENCES users(id), body TEXT NOT NULL CHECK (char_length(body) BETWEEN 1 AND 300),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

