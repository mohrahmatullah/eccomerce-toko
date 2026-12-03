-- FRD §5.2: sengketa, bukti, pesan, buku refund (nominal BIGINT Rupiah), ulasan.
CREATE TABLE disputes (
  id           UUID PRIMARY KEY,
  order_id     UUID NOT NULL REFERENCES orders(id),
  opened_by    UUID NOT NULL REFERENCES users(id),
  reason       dispute_reason NOT NULL,
  description  TEXT NOT NULL CHECK (char_length(description) BETWEEN 10 AND 1000),
  requested_amount BIGINT NOT NULL CHECK (requested_amount >= 0),
  items        JSONB,                               -- [{order_item_id, qty}]
  status       dispute_status NOT NULL DEFAULT 'OPEN',
  seller_deadline_at TIMESTAMPTZ NOT NULL,
  admin_sla_at TIMESTAMPTZ,
  decision     TEXT CHECK (decision IN ('REFUND_FULL','REFUND_PARTIAL','REJECT_COMPLAINT','DELIVERY_FAILED_UPHELD')),
  decision_amount BIGINT CHECK (decision_amount >= 0),
  return_required BOOLEAN NOT NULL DEFAULT false,
  decided_by   UUID REFERENCES users(id),
  decision_note TEXT,
  decided_at   TIMESTAMPTZ,
  created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
  CONSTRAINT dispute_amount_chk CHECK (decision <> 'REFUND_PARTIAL' OR decision_amount IS NOT NULL)
);
CREATE UNIQUE INDEX disputes_one_open_uq ON disputes (order_id) WHERE status IN ('OPEN','SELLER_RESPONDED','UNDER_REVIEW');
CREATE INDEX disputes_queue_idx ON disputes (status, admin_sla_at);

CREATE TABLE dispute_evidence (
  id UUID PRIMARY KEY, dispute_id UUID NOT NULL REFERENCES disputes(id) ON DELETE CASCADE,
  submitted_by UUID NOT NULL REFERENCES users(id), media_id UUID NOT NULL REFERENCES media_files(id),
  side actor_type NOT NULL, created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE dispute_messages (
  id BIGSERIAL PRIMARY KEY, dispute_id UUID NOT NULL REFERENCES disputes(id) ON DELETE CASCADE,
  sender_id UUID NOT NULL REFERENCES users(id), sender_role actor_type NOT NULL,
  body TEXT NOT NULL CHECK (char_length(body) BETWEEN 1 AND 1000), created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE refund_ledger (
  id UUID PRIMARY KEY, dispute_id UUID NOT NULL UNIQUE REFERENCES disputes(id),
  order_id UUID NOT NULL REFERENCES orders(id), buyer_id UUID NOT NULL REFERENCES users(id), store_id UUID NOT NULL REFERENCES stores(id),
  amount BIGINT NOT NULL CHECK (amount > 0), status refund_status NOT NULL DEFAULT 'PENDING',
  due_at TIMESTAMPTZ NOT NULL, seller_proof_media_id UUID REFERENCES media_files(id),
  settled_at TIMESTAMPTZ, note TEXT, created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX refund_open_idx ON refund_ledger (status, due_at) WHERE status IN ('PENDING','SELLER_CLAIMS_PAID');

CREATE TABLE reviews (
  id UUID PRIMARY KEY, order_id UUID NOT NULL UNIQUE REFERENCES orders(id),
  buyer_id UUID NOT NULL REFERENCES users(id), store_id UUID NOT NULL REFERENCES stores(id),
  rating SMALLINT NOT NULL CHECK (rating BETWEEN 1 AND 5), comment TEXT CHECK (char_length(comment) <= 500),
  is_hidden BOOLEAN NOT NULL DEFAULT false, created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

