-- FRD §5.2: toko, media, katalog, keranjang. Uang BIGINT Rupiah; koordinat GEOGRAPHY(Point,4326) (lng, lat).
-- ===== Toko =====
CREATE TABLE stores (
  id            UUID PRIMARY KEY,
  owner_id      UUID NOT NULL UNIQUE REFERENCES users(id),
  name          TEXT NOT NULL CHECK (char_length(name) BETWEEN 3 AND 60),
  slug          TEXT NOT NULL UNIQUE,
  description   TEXT CHECK (char_length(description) <= 1000),
  address_text  TEXT NOT NULL,
  location      GEOGRAPHY(Point,4326) NOT NULL,
  location_changed_at TIMESTAMPTZ,
  pending_location GEOGRAPHY(Point,4326),          -- menunggu re-approval
  delivery_radius_m INT NOT NULL CHECK (delivery_radius_m BETWEEN 100 AND 50000),
  is_open_manual BOOLEAN NOT NULL DEFAULT false,
  closed_until   TIMESTAMPTZ,
  status        store_status NOT NULL DEFAULT 'DRAFT',
  status_reason TEXT,
  approved_by   UUID REFERENCES users(id),
  approved_at   TIMESTAMPTZ,
  fee_mode      delivery_fee_mode NOT NULL DEFAULT 'FREE',
  fee_flat      BIGINT NOT NULL DEFAULT 0 CHECK (fee_flat >= 0),
  fee_tiers     JSONB,                             -- [{"up_to_m":1000,"fee":0},...]
  min_order_amount BIGINT NOT NULL DEFAULT 0 CHECK (min_order_amount >= 0),
  est_prep_minutes INT NOT NULL DEFAULT 15,
  cover_media_id UUID,
  timezone      TEXT NOT NULL DEFAULT 'Asia/Jakarta',
  rating_avg    NUMERIC(3,2),
  rating_count  INT NOT NULL DEFAULT 0,
  accept_rate_30d NUMERIC(5,2),
  last_seen_at  TIMESTAMPTZ,                       -- heartbeat app penjual
  ktp_hash      BYTEA UNIQUE,                      -- sha256(nik+pepper)
  ktp_last4     TEXT,
  ktp_enc       BYTEA,                             -- NIK terenkripsi AES-GCM
  created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
  CONSTRAINT fee_tiers_chk CHECK (fee_mode <> 'TIERED' OR fee_tiers IS NOT NULL)
);
CREATE INDEX stores_loc_gix ON stores USING GIST (location);
CREATE INDEX stores_active_idx ON stores (status) WHERE status='ACTIVE';
CREATE INDEX stores_name_trgm ON stores USING GIN (name gin_trgm_ops);
CREATE TRIGGER stores_upd BEFORE UPDATE ON stores FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE store_hours (
  store_id   UUID NOT NULL REFERENCES stores(id) ON DELETE CASCADE,
  weekday    SMALLINT NOT NULL CHECK (weekday BETWEEN 0 AND 6),  -- 0=Senin
  open_time  TIME NOT NULL,
  close_time TIME NOT NULL,
  PRIMARY KEY (store_id, weekday, open_time)
);

CREATE TABLE media_files (
  id          UUID PRIMARY KEY,
  owner_id    UUID NOT NULL REFERENCES users(id),
  purpose     TEXT NOT NULL CHECK (purpose IN ('KTP','SELFIE','STORE','PRODUCT','DISPUTE_PHOTO','DISPUTE_VIDEO','HANDOVER','DELIVERY_FAIL','AVATAR')),
  object_key  TEXT NOT NULL UNIQUE,
  mime_type   TEXT NOT NULL,
  size_bytes  BIGINT NOT NULL CHECK (size_bytes > 0),
  sha256      BYTEA,
  is_private  BOOLEAN NOT NULL DEFAULT true,       -- KTP/selfie/bukti = akses via signed URL berumur pendek
  verified_at TIMESTAMPTZ,                         -- lolos cek magic-bytes
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE store_documents (
  id        UUID PRIMARY KEY,
  store_id  UUID NOT NULL REFERENCES stores(id) ON DELETE CASCADE,
  doc_type  TEXT NOT NULL CHECK (doc_type IN ('KTP','SELFIE_KTP','STORE_FRONT')),
  media_id  UUID NOT NULL REFERENCES media_files(id),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE service_areas (                       -- opsional: poligon wilayah operasi
  id UUID PRIMARY KEY, name TEXT NOT NULL, area GEOGRAPHY(MultiPolygon,4326) NOT NULL, is_active BOOLEAN NOT NULL DEFAULT true
);
CREATE INDEX service_areas_gix ON service_areas USING GIST (area);

-- ===== Katalog =====
CREATE TABLE categories (
  id         UUID PRIMARY KEY,
  parent_id  UUID REFERENCES categories(id),
  name       TEXT NOT NULL,
  slug       TEXT NOT NULL UNIQUE,
  icon       TEXT,
  sort_order INT NOT NULL DEFAULT 0,
  is_active  BOOLEAN NOT NULL DEFAULT true,
  is_prohibited BOOLEAN NOT NULL DEFAULT false
);

CREATE TABLE products (
  id          UUID PRIMARY KEY,
  store_id    UUID NOT NULL REFERENCES stores(id) ON DELETE CASCADE,
  category_id UUID NOT NULL REFERENCES categories(id),
  name        TEXT NOT NULL CHECK (char_length(name) BETWEEN 3 AND 100),
  description TEXT CHECK (char_length(description) <= 2000),
  price       BIGINT NOT NULL CHECK (price BETWEEN 100 AND 50000000),
  unit        unit_type NOT NULL,
  qty_step    NUMERIC(6,3) NOT NULL DEFAULT 1 CHECK (qty_step > 0),
  min_qty     NUMERIC(8,3) NOT NULL DEFAULT 1,
  max_qty_per_order NUMERIC(8,3),
  track_stock BOOLEAN NOT NULL DEFAULT true,
  stock       NUMERIC(10,3) NOT NULL DEFAULT 0 CHECK (stock >= 0),
  status      product_status NOT NULL DEFAULT 'ACTIVE',
  moderation_flag BOOLEAN NOT NULL DEFAULT false,
  deleted_at  TIMESTAMPTZ,
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX products_store_idx ON products (store_id) WHERE deleted_at IS NULL;
CREATE INDEX products_cat_idx   ON products (category_id) WHERE deleted_at IS NULL AND status='ACTIVE';
CREATE INDEX products_name_trgm ON products USING GIN (name gin_trgm_ops);
CREATE TRIGGER products_upd BEFORE UPDATE ON products FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE product_images (
  id UUID PRIMARY KEY, product_id UUID NOT NULL REFERENCES products(id) ON DELETE CASCADE,
  media_id UUID NOT NULL REFERENCES media_files(id), sort_order SMALLINT NOT NULL DEFAULT 0,
  CHECK (sort_order BETWEEN 0 AND 4)
);

-- ===== Keranjang =====
CREATE TABLE carts (
  id UUID PRIMARY KEY, buyer_id UUID NOT NULL UNIQUE REFERENCES users(id) ON DELETE CASCADE,
  store_id UUID REFERENCES stores(id), updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE cart_items (
  cart_id UUID NOT NULL REFERENCES carts(id) ON DELETE CASCADE,
  product_id UUID NOT NULL REFERENCES products(id),
  qty NUMERIC(8,3) NOT NULL CHECK (qty > 0),
  note TEXT CHECK (char_length(note) <= 100),
  PRIMARY KEY (cart_id, product_id)
);

